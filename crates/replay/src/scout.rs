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
use crate::selection::{Selection, add_new};

/// Scouts are looked for only in the first 6 minutes (Fastest: 42 ms a frame).
const EARLY_FRAMES: u32 = 6 * 60 * 1000 / 42;

/// The starting units are those selected in the first 10 seconds.
const START_FRAMES: u32 = 10 * 1000 / 42;

/// The order "move", as a targeted order carries it.
const ORDER_MOVE: u8 = 0x06;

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
    selection: Selection,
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
    /// Moves given to each scout of `found`, from the one that sent it away.
    pub trails: Vec<Vec<GroundMove>>,
}

/// Scouts reported per player.
pub const MAX_SCOUTS: usize = 2;
/// A second scout leaves before 3:00; later, units sent far are an attack.
const SECOND_SCOUT_FRAMES: u32 = 3 * 60 * 1000 / 42;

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
            add_new(&mut self.starting, self.selection.units());
        }
        self.selection.feed(cmd);
        match cmd.op {
            // The selected units are producers.
            op::TRAIN | op::TRAIN_FIGHTER | op::TECH | op::UPGRADE | op::BUILDING_MORPH => {
                add_new(&mut self.producers, self.selection.units());
            }
            op::UNIT_MORPH if cmd.u16_at(0) != Some(UnitType::DRONE.raw()) => {
                self.not_workers.extend(self.selection.units().iter().copied());
            }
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

    fn order(&mut self, cmd: &RawCommand, is_move: bool, far: u32) {
        let Some(order) = TargetedOrder::read(cmd, is_move) else { return };
        let frame = cmd.frame;
        if order.unit != 0 {
            // A right click on a unit: the first one marks the base.
            self.miners.extend(self.selection.units().iter().copied());
            if self.base.is_none() {
                self.base = Some(order.target);
            }
            return;
        }
        if frame < START_FRAMES {
            // Moved to the ground in the first seconds: an Overlord or a rally.
            self.not_workers.extend(self.selection.units().iter().copied());
            return;
        }
        if order.is_move && self.selection.units().len() == 1 && frame <= EARLY_FRAMES {
            let ground = GroundMove { frame, target: order.target };
            self.moves.push(ground);
            if let Some(scout) = self.scouts.iter().position(|scout| self.selection.units().first() == Some(scout)) {
                self.trails[scout].push(ground);
            }
        }
        let limit = if self.found.is_empty() { EARLY_FRAMES } else { SECOND_SCOUT_FRAMES };
        if self.found.len() >= MAX_SCOUTS || !order.is_move || frame > limit || self.selection.units().len() != 1 {
            return;
        }
        let Some(base) = self.base else { return };
        let unit = self.selection.units()[0];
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
            self.trails.push(vec![GroundMove { frame, target: order.target }]);
            self.found.push(frame);
            self.scouts.push(unit);
        }
    }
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
