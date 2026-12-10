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

use crate::commands::RawCommand;

/// Scouts are looked for only in the first 6 minutes (Fastest: 42 ms a frame).
const EARLY_FRAMES: u32 = 6 * 60 * 1000 / 42;

/// The starting units are those selected in the first 10 seconds.
const START_FRAMES: u32 = 10 * 1000 / 42;

const TARGETED_MOVE: u8 = 0x06;
const DRONE: u16 = 41;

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
    base: Option<(u16, u16)>,
    /// Zerg: a unit moved in the first seconds is the Overlord, even if a
    /// group selection sent it to the minerals with the Drones.
    zerg: bool,
    /// Frames the scouts left, at most [`MAX_SCOUTS`], and the units sent.
    pub found: Vec<u32>,
    scouts: Vec<u16>,
    /// Moves to the ground given to a single unit: frame and target, in pixels.
    pub moves: Vec<(u32, u16, u16)>,
}

/// Scouts reported per player.
pub const MAX_SCOUTS: usize = 2;
/// A second scout leaves before 3:00; later, units sent far are an attack.
const SECOND_SCOUT_FRAMES: u32 = 3 * 60 * 1000 / 42;

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

/// Tags of a select command: 2 bytes each before 1.21, 4 bytes after.
fn tags(p: &[u8], stride: usize) -> Vec<u16> {
    let n = p.first().copied().unwrap_or(0) as usize;
    (0..n).filter_map(|i| p.get(1 + i * stride..3 + i * stride).map(|b| u16_at(b, 0))).collect()
}

impl Scouting {
    pub fn new(zerg: bool) -> Self {
        Scouting { zerg, ..Default::default() }
    }

    /// The player's base, in pixels, once known.
    pub fn base(&self) -> Option<(u16, u16)> {
        self.base
    }

    /// `far` is the distance, in pixels, beyond which a target counts as far.
    pub fn feed(&mut self, cmd: &RawCommand, far: u32) {
        let p = cmd.payload;
        if cmd.frame <= START_FRAMES {
            for &t in &self.selection {
                if !self.starting.contains(&t) {
                    self.starting.push(t);
                }
            }
        }
        match cmd.op {
            0x09 => self.selection = tags(p, 2),
            0x63 => self.selection = tags(p, 4),
            0x0a | 0x64 => {
                let add = tags(p, if cmd.op == 0x0a { 2 } else { 4 });
                for t in add {
                    if !self.selection.contains(&t) {
                        self.selection.push(t);
                    }
                }
            }
            0x0b | 0x65 => {
                let gone = tags(p, if cmd.op == 0x0b { 2 } else { 4 });
                self.selection.retain(|t| !gone.contains(t));
            }
            0x13 => {
                let group = p[1] as usize % 10;
                match p[0] {
                    0 => self.groups[group] = self.selection.clone(),
                    1 => self.selection = self.groups[group].clone(),
                    2 => {
                        for t in self.selection.clone() {
                            if !self.groups[group].contains(&t) {
                                self.groups[group].push(t);
                            }
                        }
                    }
                    _ => {}
                }
            }
            // Train, research, upgrade, building morph, Nydus/fighters: the
            // selected units are producers.
            0x1f | 0x27 | 0x30 | 0x32 | 0x35 => {
                for &t in &self.selection {
                    if !self.producers.contains(&t) {
                        self.producers.push(t);
                    }
                }
            }
            0x23 if u16_at(p, 0) != DRONE => self.not_workers.extend(self.selection.iter().copied()),
            0x0c if self.base.is_none() && p[0] != 0x47 => {
                self.base = Some((u16_at(p, 1) * 32 + 16, u16_at(p, 3) * 32 + 16));
            }
            0x14 | 0x60 => self.order(cmd.frame, u16_at(p, 0), u16_at(p, 2), u16_at(p, 4), true, far),
            0x15 => self.order(cmd.frame, u16_at(p, 0), u16_at(p, 2), u16_at(p, 4), p[8] == TARGETED_MOVE, far),
            0x61 => self.order(cmd.frame, u16_at(p, 0), u16_at(p, 2), u16_at(p, 4), p[10] == TARGETED_MOVE, far),
            _ => {}
        }
    }

    fn order(&mut self, frame: u32, x: u16, y: u16, target: u16, moving: bool, far: u32) {
        if target != 0 {
            // A right click on a unit: the first one marks the base.
            self.miners.extend(self.selection.iter().copied());
            if self.base.is_none() {
                self.base = Some((x, y));
            }
            return;
        }
        if frame < START_FRAMES {
            // Moved to the ground in the first seconds: an Overlord or a rally.
            self.not_workers.extend(self.selection.iter().copied());
            return;
        }
        if moving && self.selection.len() == 1 && frame <= EARLY_FRAMES {
            self.moves.push((frame, x, y));
        }
        let limit = if self.found.is_empty() { EARLY_FRAMES } else { SECOND_SCOUT_FRAMES };
        if self.found.len() >= MAX_SCOUTS || !moving || frame > limit || self.selection.len() != 1 {
            return;
        }
        let Some((bx, by)) = self.base else { return };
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
        let dx = x.abs_diff(bx) as u64;
        let dy = y.abs_diff(by) as u64;
        if dx * dx + dy * dy >= (far as u64) * (far as u64) {
            self.found.push(frame);
            self.scouts.push(unit);
        }
    }
}

/// Distance in pixels beyond which a target counts as far: half the map's
/// larger side (map sizes are in 32-pixel tiles). A quarter took the worker
/// sent to build at the natural expansion for a scout.
pub fn far_distance(map_width: u16, map_height: u16) -> u32 {
    (map_width.max(map_height).max(64) as u32 * 32) / 2
}

/// Distance in pixels beyond which a worker has left its main base, to the
/// natural expansion or further: a quarter of the map's larger side.
pub fn natural_distance(map_width: u16, map_height: u16) -> u32 {
    (map_width.max(map_height).max(64) as u32 * 32) / 4
}
