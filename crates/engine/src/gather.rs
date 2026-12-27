//! Gathering, worker by worker (docs/engine/mechanics/economy.md).
//!
//! Each worker loops: walk to a mineral field, wait while another worker mines it, mine, carry 8 minerals back
//! to the town hall, where they are added to the player. Gas works the same way with a refinery, one worker
//! inside at a time. Order durations are multiples of the 9-frame order cycle (reference traces).
//!
//! Still approximate: walking time comes from the straight distance (no pathfinding or collisions), workers
//! are spread evenly over the fields instead of following the player's clicks, and the mining time is its
//! measured average instead of the game's random draw.

use std::collections::BTreeMap;

use replay::ids::UnitType;
use replay::position::Position;

use crate::economy::Economy;
use crate::map::Map;
use crate::world::{PlayerId, UnitId, World};
use crate::{Approximation, ORDER_CYCLE, Precision, rules};

/// Minerals or gas carried per trip (ECO-CYC-003).
const CARGO: u8 = 8;
/// Average mining time; measured 75 to 84 frames, most often 82 (ECO-CYC-002).
const MINING_FRAMES: u32 = 80;
/// Time inside a refinery (reference traces: 37 frames).
const HARVEST_GAS_FRAMES: u32 = 37;
/// Walk to a refinery next to the town hall (reference traces: most often 37 frames).
const TO_GAS_FRAMES: u32 = 37;
/// Walk back from it (reference traces: most often 36 frames).
const FROM_GAS_FRAMES: u32 = 36;
/// Worker top speed.
const SPEED_PX_PER_FRAME: f64 = 5.0;
/// Turn and start time added to each walk.
const START_FRAMES: f64 = 18.0;
/// Distance from a town hall within which a resource belongs to its base, in pixels.
const BASE_RADIUS: u64 = 320;
/// Workers a refinery takes.
const GAS_WORKERS: usize = 3;

/// Half of the width and height of something workers walk to, in pixels.
struct HalfSize {
    width: u32,
    height: u32,
}

const TOWN_HALL: HalfSize = HalfSize { width: 64, height: 48 };
const MINERAL_FIELD: HalfSize = HalfSize { width: 32, height: 16 };
const GEYSER: HalfSize = HalfSize { width: 64, height: 32 };

/// Identifies a mineral field or geyser: its index in [`Map::resources`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ResourceId(usize);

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
    resource: ResourceId,
    town_hall: TownHall,
    phase: Phase,
}

/// Where a player's workers take what they gather.
#[derive(Debug, Clone, Copy)]
struct TownHall {
    position: Position,
}

/// Gathering simulated worker by worker.
#[derive(Debug)]
pub(crate) struct GatherEconomy {
    map: Map,
    /// In unit order, so that every run of a replay gives the same result.
    workers: BTreeMap<UnitId, Worker>,
    /// Frame each resource becomes free.
    free_at: Vec<u32>,
    /// What each resource still holds.
    left: Vec<u32>,
}

impl GatherEconomy {
    pub(crate) fn new(map: Map) -> Self {
        let left: Vec<u32> = map.resources.iter().map(|r| r.amount).collect();
        GatherEconomy { map, workers: BTreeMap::new(), free_at: vec![0; left.len()], left }
    }

    fn is_minerals(&self, resource: ResourceId) -> bool {
        self.map.resources[resource.0].is_minerals()
    }

    fn workers_on(&self, resource: ResourceId) -> usize {
        self.workers.values().filter(|w| w.resource == resource).count()
    }

    /// Frames to walk between a town hall and a resource, rounded up to the order cycle.
    fn walk_frames(&self, town_hall: TownHall, resource: ResourceId) -> u32 {
        let resource = &self.map.resources[resource.0];
        let size = if resource.is_minerals() { MINERAL_FIELD } else { GEYSER };
        let x = resource.position.x.abs_diff(town_hall.position.x).saturating_sub(TOWN_HALL.width + size.width);
        let y = resource.position.y.abs_diff(town_hall.position.y).saturating_sub(TOWN_HALL.height + size.height);
        let frames = (f64::from(x).hypot(f64::from(y)) / SPEED_PX_PER_FRAME + START_FRAMES).ceil();
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "positive, and bounded by the size of a map")]
        let frames = frames as u32;
        frames.div_ceil(ORDER_CYCLE) * ORDER_CYCLE
    }

    /// Frames to carry the cargo back.
    fn return_frames(&self, worker: &Worker) -> u32 {
        if self.is_minerals(worker.resource) { self.walk_frames(worker.town_hall, worker.resource) } else { FROM_GAS_FRAMES }
    }

    /// Mineral fields of the base of a town hall that still have minerals.
    fn fields_near(&self, town_hall: TownHall) -> impl Iterator<Item = ResourceId> {
        self.map.resources.iter().zip(&self.left).enumerate().filter_map(move |(i, (resource, &left))| {
            let is_near = resource.position.distance_squared(town_hall.position) <= BASE_RADIUS.pow(2);
            (resource.is_minerals() && left > 0 && is_near).then_some(ResourceId(i))
        })
    }

    /// A worker sent to the mineral field with the fewest workers among the player's bases, nearest first.
    fn send_to_minerals(&self, town_halls: &[TownHall], frame: u32) -> Option<Worker> {
        let fields = town_halls.iter().flat_map(|&hall| self.fields_near(hall).map(move |field| (field, hall)));
        let (resource, town_hall) = fields.min_by_key(|&(field, hall)| (self.workers_on(field), self.walk_frames(hall, field)))?;
        Some(Worker { resource, town_hall, phase: Phase::To(frame + self.walk_frames(town_hall, resource)) })
    }

    /// Moves workers from minerals to a refinery until it has three.
    fn fill_refinery(&mut self, world: &World, owner: PlayerId, refinery: Position, town_halls: &[TownHall], frame: u32) {
        let geyser = self.map.resources.iter().position(|r| !r.is_minerals() && r.position == refinery).map(ResourceId);
        let nearest = town_halls.iter().min_by_key(|hall| hall.position.distance_squared(refinery));
        let (Some(resource), Some(&town_hall)) = (geyser, nearest) else { return };
        let missing = GAS_WORKERS.saturating_sub(self.workers_on(resource));
        let miners = self.workers.iter().filter(|(id, w)| world[**id].owner == owner && self.is_minerals(w.resource));
        let moved: Vec<UnitId> = miners.map(|(id, _)| *id).take(missing).collect();
        for id in moved {
            self.workers.insert(id, Worker { resource, town_hall, phase: Phase::To(frame + TO_GAS_FRAMES) });
        }
    }

    /// Gives a player's workers something to gather.
    fn assign(&mut self, world: &World, owner: PlayerId, frame: u32) {
        // A Hatchery takes minerals once it is finished.
        let town_halls: Vec<TownHall> = world
            .units_of(owner)
            .filter(|(_, u)| rules::is_town_hall(u.kind) && (u.kind != UnitType::HATCHERY || u.is_complete()))
            .filter_map(|(_, u)| Some(TownHall { position: u.position? }))
            .collect();
        if town_halls.is_empty() {
            return;
        }
        let refineries = world.units_of(owner).filter(|(_, u)| rules::is_refinery(u.kind) && u.is_complete());
        for position in refineries.filter_map(|(_, u)| u.position) {
            self.fill_refinery(world, owner, position, &town_halls, frame);
        }
        for (id, unit) in world.units_of(owner) {
            let is_idle = rules::is_worker(unit.kind) && unit.is_complete() && unit.busy_until <= frame && !self.workers.contains_key(&id);
            if is_idle && let Some(worker) = self.send_to_minerals(&town_halls, frame) {
                self.workers.insert(id, worker);
            }
        }
    }

    /// What a worker does on a frame.
    fn advance(&mut self, world: &mut World, id: UnitId, mut worker: Worker, frame: u32) -> Worker {
        let resource = worker.resource;
        let is_minerals = self.is_minerals(resource);
        match worker.phase {
            Phase::To(arrival) if arrival <= frame => worker.phase = Phase::Wait,
            Phase::Work(end) if end <= frame => worker.phase = Phase::Back(frame + self.return_frames(&worker)),
            Phase::Back(arrival) if arrival <= frame => {
                let owner = world[id].owner;
                if is_minerals {
                    world[owner].add_minerals(CARGO.into());
                } else {
                    world[owner].add_gas(CARGO.into());
                }
                let left = &mut self.left[resource.0];
                *left = left.saturating_sub(CARGO.into());
                worker.phase = Phase::To(match (*left, is_minerals) {
                    (0, _) => frame,
                    (_, true) => frame + self.walk_frames(worker.town_hall, resource),
                    (_, false) => frame + TO_GAS_FRAMES,
                });
            }
            _ => {}
        }
        if worker.phase == Phase::Wait && self.free_at[resource.0] <= frame {
            let end = frame + if is_minerals { MINING_FRAMES } else { HARVEST_GAS_FRAMES };
            self.free_at[resource.0] = end;
            worker.phase = Phase::Work(end);
        }
        worker
    }
}

impl Economy for GatherEconomy {
    fn step(&mut self, world: &mut World, frame: u32) {
        // Workers that died, morphed or went to build leave gathering.
        self.workers.retain(|&id, _| {
            let unit = &world[id];
            rules::is_worker(unit.kind) && unit.is_complete() && unit.busy_until <= frame
        });
        for owner in world.player_ids() {
            self.assign(world, owner, frame);
        }
        let ids: Vec<UnitId> = self.workers.keys().copied().collect();
        for id in ids {
            let worker = self.advance(world, id, self.workers[&id], frame);
            self.workers.insert(id, worker);
        }
        // Exhausted fields send their workers elsewhere.
        self.workers.retain(|_, w| self.left[w.resource.0] > 0);
    }

    fn precision(&self) -> Precision {
        Precision::Approximate(Approximation::Income)
    }
}
