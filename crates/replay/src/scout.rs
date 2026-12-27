//! Scouting: when a player first sends a worker to look at the map.
//!
//! A replay does not say which unit is a worker. It records selections (unit
//! tags), hotkey groups and right clicks or moves with a map position. The
//! rule, documented in `docs/PRODUCTION-QUEUES.md`:
//!
//! - the player's base is where the first right click on a unit lands (the
//!   workers sent to the minerals at the start), or else the first building;
//! - a scout is a right click or a move to the ground, far from the base,
//!   given to a single selected unit that never produced anything (a town
//!   hall's right click is its rally point), in the early game. Far is half
//!   the map's larger side: a worker sent to the natural expansion to build
//!   is not a scout;
//! - a second worker sent far later is a second scout (a Protoss sends one
//!   around 1:30 when the first did not find the enemy at the first place it
//!   looked). At most two are reported.
//!
//! In the early game the only mobile units are workers and Zerg Overlords.
//! Overlords are left out when the replay shows them: a starting unit that
//! never mined, or a larva morphed into something other than a Drone.
//! Payload layouts follow screp v1.14.2 (`repcmd/types.go`).

use crate::commands::{ORDER_BUILDING_LAND, RawCommand, op};
use crate::ids::UnitType;
use crate::position::{Position, TILE_SIZE, TilePosition};

/// Scouts are looked for only in the first 6 minutes (Fastest: 42 ms a frame).
const EARLY_FRAMES: u32 = 6 * 60 * 1000 / 42;

/// The starting units are those selected in the first 10 seconds.
const START_FRAMES: u32 = 10 * 1000 / 42;

/// The order "move", as a targeted order carries it.
const ORDER_MOVE: u8 = 0x06;

/// Bytes of a unit tag in a selection, before and since 1.21.
const SHORT_TAG: usize = 2;
const LONG_TAG: usize = 4;

/// What a hotkey command does with its group.
mod hotkey {
    pub(super) const ASSIGN: u8 = 0;
    pub(super) const RECALL: u8 = 1;
    pub(super) const ADD: u8 = 2;
}

/// A move to the ground given to a single unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroundMove {
    /// Frame of the command.
    pub frame: u32,
    /// Where it goes.
    pub target: Position,
}

/// Per-player tracker, fed with every command of that player.
#[derive(Debug, Default, Clone)]
pub struct Scouting {
    selection: Vec<u16>,
    groups: [Vec<u16>; 10],
    producers: Vec<u16>,
    /// Units sent to a unit (minerals, gas): workers.
    miners: Vec<u16>,
    /// Units selected in the first seconds (the starting units).
    starting: Vec<u16>,
    /// Larvae morphed into something other than a Drone (Overlords...).
    not_workers: Vec<u16>,
    base: Option<Position>,
    /// Zerg: a unit moved in the first seconds is the Overlord, even if a
    /// group selection sent it to the minerals with the Drones.
    zerg: bool,
    /// Frames the scouts left, at most [`MAX_SCOUTS`], and the units sent.
    pub found: Vec<u32>,
    scouts: Vec<u16>,
    /// Moves to the ground given to a single unit, in order.
    pub moves: Vec<GroundMove>,
    /// Moves given to the first scout, from the one that sent it away.
    pub trail: Vec<GroundMove>,
}

/// Scouts reported per player.
pub const MAX_SCOUTS: usize = 2;
/// A second scout leaves before 3:00; later, units sent far are an attack.
const SECOND_SCOUT_FRAMES: u32 = 3 * 60 * 1000 / 42;

/// Tags of a select command, each of `size` bytes; the first two tell the unit.
fn tags(cmd: &RawCommand, size: usize) -> Vec<u16> {
    let count = cmd.payload.first().copied().map_or(0, usize::from);
    (0..count).filter_map(|i| cmd.u16_at(1 + i * size)).collect()
}

/// An order with a target on the map.
struct TargetedOrder {
    target: Position,
    /// Tag of the unit under the target; 0 for the ground.
    unit: u16,
    /// A right click or a move, and not an attack or any other order.
    is_move: bool,
}

impl TargetedOrder {
    fn read(cmd: &RawCommand, is_move: bool) -> Option<Self> {
        let target = Position { x: cmd.u16_at(0)?.into(), y: cmd.u16_at(2)?.into() };
        Some(TargetedOrder { target, unit: cmd.u16_at(4)?, is_move })
    }
}

impl Scouting {
    /// A tracker for a player; `zerg` tells whether the player has Overlords.
    pub fn new(zerg: bool) -> Self {
        Scouting { zerg, ..Default::default() }
    }

    /// The player's base, in pixels, once known.
    pub fn base(&self) -> Option<Position> {
        self.base
    }

    /// Takes the player's next command.
    ///
    /// `far` is the distance, in pixels, beyond which a target counts as far.
    pub fn feed(&mut self, cmd: &RawCommand, far: u32) {
        if cmd.frame <= START_FRAMES {
            add_new(&mut self.starting, &self.selection);
        }
        match cmd.op {
            op::SELECT => self.selection = tags(cmd, SHORT_TAG),
            op::SELECT_121 => self.selection = tags(cmd, LONG_TAG),
            op::SELECT_ADD => add_new(&mut self.selection, &tags(cmd, SHORT_TAG)),
            op::SELECT_ADD_121 => add_new(&mut self.selection, &tags(cmd, LONG_TAG)),
            op::SELECT_REMOVE => remove(&mut self.selection, &tags(cmd, SHORT_TAG)),
            op::SELECT_REMOVE_121 => remove(&mut self.selection, &tags(cmd, LONG_TAG)),
            op::HOTKEY => self.hotkey(cmd.payload),
            // The selected units are producers.
            op::TRAIN | op::TRAIN_FIGHTER | op::TECH | op::UPGRADE | op::BUILDING_MORPH => add_new(&mut self.producers, &self.selection),
            op::UNIT_MORPH if cmd.u16_at(0) != Some(UnitType::DRONE.raw()) => self.not_workers.extend(self.selection.iter().copied()),
            op::BUILD if self.base.is_none() && cmd.payload.first() != Some(&ORDER_BUILDING_LAND) => {
                if let (Some(x), Some(y)) = (cmd.u16_at(1), cmd.u16_at(3)) {
                    self.base = Some(TilePosition::new(x, y).center());
                }
            }
            op::RIGHT_CLICK | op::RIGHT_CLICK_121 => self.order(cmd, true, far),
            op::TARGETED_ORDER => self.order(cmd, cmd.payload.get(8) == Some(&ORDER_MOVE), far),
            op::TARGETED_ORDER_121 => self.order(cmd, cmd.payload.get(10) == Some(&ORDER_MOVE), far),
            _ => {}
        }
    }

    fn hotkey(&mut self, payload: &[u8]) {
        let &[action, group, ..] = payload else { return };
        let group = usize::from(group) % self.groups.len();
        match action {
            hotkey::ASSIGN => self.groups[group].clone_from(&self.selection),
            hotkey::RECALL => self.selection.clone_from(&self.groups[group]),
            hotkey::ADD => add_new(&mut self.groups[group], &self.selection),
            _ => {}
        }
    }

    fn order(&mut self, cmd: &RawCommand, is_move: bool, far: u32) {
        let Some(order) = TargetedOrder::read(cmd, is_move) else { return };
        let frame = cmd.frame;
        if order.unit != 0 {
            // A right click on a unit: the first one marks the base.
            self.miners.extend(self.selection.iter().copied());
            if self.base.is_none() {
                self.base = Some(order.target);
            }
            return;
        }
        if frame < START_FRAMES {
            // Moved to the ground in the first seconds: an Overlord or a rally.
            self.not_workers.extend(self.selection.iter().copied());
            return;
        }
        if order.is_move && self.selection.len() == 1 && frame <= EARLY_FRAMES {
            let ground = GroundMove { frame, target: order.target };
            self.moves.push(ground);
            if !self.scouts.is_empty() && self.scouts.first() == self.selection.first() {
                self.trail.push(ground);
            }
        }
        let limit = if self.found.is_empty() { EARLY_FRAMES } else { SECOND_SCOUT_FRAMES };
        if self.found.len() >= MAX_SCOUTS || !order.is_move || frame > limit || self.selection.len() != 1 {
            return;
        }
        let Some(base) = self.base else { return };
        let unit = self.selection[0];
        // A scout sent somewhere else is still the same scout.
        if self.scouts.contains(&unit) {
            return;
        }
        // A starting unit that never mined is the Zerg's first Overlord.
        let overlord = self.starting.contains(&unit) && !self.miners.contains(&unit);
        if overlord || self.producers.contains(&unit) || (self.not_workers.contains(&unit) && (self.zerg || !self.miners.contains(&unit))) {
            return;
        }
        if !order.target.is_within(base, far) {
            if self.scouts.is_empty() {
                self.trail.push(GroundMove { frame, target: order.target });
            }
            self.found.push(frame);
            self.scouts.push(unit);
        }
    }
}

/// Adds the units a list does not have yet.
fn add_new(list: &mut Vec<u16>, units: &[u16]) {
    for unit in units {
        if !list.contains(unit) {
            list.push(*unit);
        }
    }
}

fn remove(list: &mut Vec<u16>, units: &[u16]) {
    list.retain(|unit| !units.contains(unit));
}

/// The larger side of a map, in pixels. A map is at least 64 tiles wide.
fn larger_side(map_width: u16, map_height: u16) -> u32 {
    u32::from(map_width.max(map_height).max(64)) * TILE_SIZE
}

/// Distance in pixels beyond which a target counts as far: half the map's
/// larger side (map sizes are in tiles). A quarter took the worker
/// sent to build at the natural expansion for a scout.
pub fn far_distance(map_width: u16, map_height: u16) -> u32 {
    larger_side(map_width, map_height) / 2
}

/// Distance in pixels beyond which a worker has left its main base, to the
/// natural expansion or further: a quarter of the map's larger side.
pub fn natural_distance(map_width: u16, map_height: u16) -> u32 {
    larger_side(map_width, map_height) / 4
}
