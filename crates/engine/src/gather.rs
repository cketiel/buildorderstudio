//! Gathering, worker by worker (docs/engine/mechanics/economy.md).
//!
//! Each worker loops: walk to a mineral field, wait while another worker mines it, mine, carry 8 minerals back
//! to the town hall, where they are added to the player. Gas works the same way with a refinery, one worker
//! inside at a time. Order durations are multiples of the 9-frame order cycle (reference traces).
//!
//! Still approximate: walking time comes from the straight distance (no pathfinding or collisions), workers
//! are spread evenly over the fields instead of following the player's clicks, and the mining time is its
//! measured average instead of the game's random draw.

use std::collections::HashMap;

use crate::economy::Economy;
use crate::map::Map;
use crate::world::{UnitId, UnitState, World};
use crate::{Approximation, Precision};

/// Minerals or gas carried per trip (ECO-CYC-003).
const CARGO: i32 = 8;
/// Average mining time; measured 75 to 84 frames, most often 82 (ECO-CYC-002).
const MINING: u32 = 80;
/// Time inside a refinery (reference traces: 37 frames).
const HARVEST_GAS: u32 = 37;
/// Walk to and from a refinery next to the town hall (reference traces: most often 37 and 36 frames).
const TO_GAS: u32 = 37;
const FROM_GAS: u32 = 36;
/// Worker top speed, pixels per frame, and the turn and start time added to each walk.
const SPEED: f64 = 5.0;
const START: f64 = 18.0;
/// Order cycle: durations round up to it.
const CYCLE: u32 = 9;
/// Distance from a town hall within which a resource belongs to its base, in pixels.
const BASE_RADIUS: i32 = 320;
/// Workers a refinery takes.
const GAS_WORKERS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Walking to the resource, arriving on the frame.
    To(u32),
    /// Waiting for the resource to be free.
    Wait,
    /// Mining or harvesting until the frame.
    Work(u32),
    /// Carrying the cargo back, arriving on the frame.
    Back(u32),
}

#[derive(Debug, Clone, Copy)]
struct Worker {
    /// Index in [`Map::resources`].
    resource: usize,
    hall: UnitId,
    phase: Phase,
}

/// Gathering simulated worker by worker.
pub struct GatherEconomy {
    map: Map,
    workers: HashMap<UnitId, Worker>,
    /// Frame each resource becomes free.
    free_at: Vec<u32>,
    left: Vec<u32>,
}

impl GatherEconomy {
    pub fn new(map: Map) -> Self {
        let n = map.resources.len();
        let left = map.resources.iter().map(|r| r.amount).collect();
        GatherEconomy { map, workers: HashMap::new(), free_at: vec![0; n], left }
    }

    /// Frames to walk between a town hall and a resource, rounded up to the order cycle.
    fn walk(&self, hall: (i32, i32), resource: usize) -> u32 {
        let r = &self.map.resources[resource];
        let (hw, hh) = (64, 48);
        let (rw, rh) = if r.is_minerals() { (32, 16) } else { (64, 32) };
        let dx = ((r.x as i32 - hall.0).abs() - hw - rw).max(0) as f64;
        let dy = ((r.y as i32 - hall.1).abs() - hh - rh).max(0) as f64;
        let frames = (dx.hypot(dy) / SPEED + START).ceil() as u32;
        frames.div_ceil(CYCLE).max(1) * CYCLE
    }

    /// Resources of the base of a town hall.
    fn near(&self, hall: (i32, i32), minerals: bool) -> Vec<usize> {
        (0..self.map.resources.len())
            .filter(|&i| {
                let r = &self.map.resources[i];
                r.is_minerals() == minerals
                    && self.left[i] > 0
                    && (r.x as i32 - hall.0).pow(2) + (r.y as i32 - hall.1).pow(2) <= BASE_RADIUS * BASE_RADIUS
            })
            .collect()
    }

    /// The mineral field with the fewest workers among the player's bases, nearest first.
    fn pick_field(&self, halls: &[(UnitId, (i32, i32))]) -> Option<(usize, UnitId)> {
        let mut best: Option<(usize, u32, usize, UnitId)> = None;
        for &(h, pos) in halls {
            for f in self.near(pos, true) {
                let n = self.workers.values().filter(|w| w.resource == f).count();
                let d = self.walk(pos, f);
                if best.is_none_or(|b| (n, d) < (b.0, b.1)) {
                    best = Some((n, d, f, h));
                }
            }
        }
        best.map(|b| (b.2, b.3))
    }
}

fn is_worker(kind: u16) -> bool {
    matches!(kind, 7 | 41 | 64)
}

fn is_hall(kind: u16) -> bool {
    matches!(kind, 106 | 131..=133 | 154)
}

fn is_refinery(kind: u16) -> bool {
    matches!(kind, 110 | 149 | 157)
}

impl Economy for GatherEconomy {
    fn step(&mut self, world: &mut World, frame: u32) {
        // Workers that died, morphed or went to build leave gathering.
        self.workers.retain(|&id, _| {
            let u = &world.units[id];
            is_worker(u.kind) && u.complete() && u.busy_until <= frame
        });
        for owner in 0..world.players.len() {
            let halls: Vec<(UnitId, (i32, i32))> = world
                .units_of(owner)
                .filter(|(_, u)| is_hall(u.kind) && u.state != UnitState::Removed && u.pos != (0, 0) && (u.kind != 131 || u.complete()))
                .map(|(id, u)| (id, u.pos))
                .collect();
            if halls.is_empty() {
                continue;
            }
            // Refineries take three workers each.
            let refineries: Vec<(i32, i32)> =
                world.units_of(owner).filter(|(_, u)| is_refinery(u.kind) && u.complete()).map(|(_, u)| u.pos).collect();
            for pos in refineries {
                let Some(g) = (0..self.map.resources.len()).find(|&i| {
                    let r = &self.map.resources[i];
                    !r.is_minerals() && (r.x as i32, r.y as i32) == pos
                }) else {
                    continue;
                };
                let on = self.workers.values().filter(|w| w.resource == g).count();
                let hall = halls.iter().min_by_key(|(_, p)| (p.0 - pos.0).pow(2) + (p.1 - pos.1).pow(2)).unwrap().0;
                let movers: Vec<UnitId> = self
                    .workers
                    .iter()
                    .filter(|(id, w)| world.units[**id].owner == owner && self.map.resources[w.resource].is_minerals())
                    .map(|(id, _)| *id)
                    .take(GAS_WORKERS.saturating_sub(on))
                    .collect();
                for id in movers {
                    self.workers.insert(id, Worker { resource: g, hall, phase: Phase::To(frame + TO_GAS) });
                }
            }
            // Free workers start gathering from the town hall.
            let idle: Vec<UnitId> = world
                .units_of(owner)
                .filter(|(id, u)| is_worker(u.kind) && u.complete() && u.busy_until <= frame && !self.workers.contains_key(id))
                .map(|(id, _)| id)
                .collect();
            for id in idle {
                if let Some((f, h)) = self.pick_field(&halls) {
                    let pos = world.units[h].pos;
                    let walk = self.walk(pos, f);
                    self.workers.insert(id, Worker { resource: f, hall: h, phase: Phase::To(frame + walk) });
                }
            }
        }
        // Advance every worker, in unit order.
        let mut ids: Vec<UnitId> = self.workers.keys().copied().collect();
        ids.sort_unstable();
        for id in ids {
            let mut w = self.workers[&id];
            let minerals = self.map.resources[w.resource].is_minerals();
            let hall = world.units[w.hall].pos;
            match w.phase {
                Phase::To(t) if t <= frame => w.phase = Phase::Wait,
                Phase::Work(t) if t <= frame => {
                    let back = if minerals { self.walk(hall, w.resource) } else { FROM_GAS };
                    w.phase = Phase::Back(frame + back);
                }
                Phase::Back(t) if t <= frame => {
                    let p = &mut world.players[world.units[id].owner];
                    if minerals {
                        p.minerals += CARGO;
                        p.gathered.0 += CARGO;
                    } else {
                        p.gas += CARGO;
                        p.gathered.1 += CARGO;
                    }
                    self.left[w.resource] = self.left[w.resource].saturating_sub(CARGO as u32);
                    w.phase = if self.left[w.resource] == 0 {
                        Phase::To(frame)
                    } else if minerals {
                        Phase::To(frame + self.walk(hall, w.resource))
                    } else {
                        Phase::To(frame + TO_GAS)
                    };
                }
                _ => {}
            }
            if w.phase == Phase::Wait && self.free_at[w.resource] <= frame {
                let work = if minerals { MINING } else { HARVEST_GAS };
                self.free_at[w.resource] = frame + work;
                w.phase = Phase::Work(frame + work);
            }
            self.workers.insert(id, w);
        }
        // Exhausted fields send their workers elsewhere.
        let empty: Vec<UnitId> = self.workers.iter().filter(|(_, w)| self.left[w.resource] == 0).map(|(id, _)| *id).collect();
        for id in empty {
            self.workers.remove(&id);
        }
    }

    fn precision(&self) -> Precision {
        Precision::Approximate(Approximation::Income)
    }

    /// A gathering worker is on the straight line between its town hall and its resource; any other worker is
    /// taken to be at its player's first town hall.
    fn position(&self, world: &World, worker: UnitId, frame: u32) -> Option<(i32, i32)> {
        let Some(w) = self.workers.get(&worker) else {
            let owner = world.units[worker].owner;
            return world.units_of(owner).find(|(_, u)| is_hall(u.kind) && u.pos != (0, 0)).map(|(_, u)| u.pos);
        };
        let hall = world.units[w.hall].pos;
        let r = &self.map.resources[w.resource];
        let res = (r.x as i32, r.y as i32);
        let walk = self.walk(hall, w.resource).max(1) as f64;
        let at = |t: f64| (hall.0 + ((res.0 - hall.0) as f64 * t) as i32, hall.1 + ((res.1 - hall.1) as f64 * t) as i32);
        Some(match w.phase {
            Phase::To(t) => at(1.0 - (t.saturating_sub(frame) as f64 / walk).min(1.0)),
            Phase::Back(t) => at((t.saturating_sub(frame) as f64 / walk).min(1.0)),
            Phase::Wait | Phase::Work(_) => res,
        })
    }
}
