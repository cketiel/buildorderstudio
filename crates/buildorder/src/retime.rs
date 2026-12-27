//! Works out the moment of each step of a build order written by hand, from
//! the game's costs and production times (see `docs/FILE-FORMATS.md`).
//!
//! The steps keep their order. Each one is placed at the first frame, not
//! before the step above it, when the player can pay for it, has the supply,
//! has a larva (Zerg), has finished what the item requires (a Sunken Colony
//! its Creep Colony, a Hydralisk the Hydralisk Den) and has what its anchor
//! waits for (`@done`, `@pct`, `@gas`, `@min`). Workers are made one after the
//! other as the steps say, and a gas building, once finished, takes three
//! workers. The result is an estimate that keeps the steps in order; a replay
//! gives the exact times.

use replay::build_order::{Item, LARVA_FRAMES, MAX_LARVA, MS_PER_FRAME};
use replay::data;
use replay::header::Race;
use replay::ids::UnitType;

use crate::bo::{Anchor, BoFile, Step, supply_delta};

mod requirements;

use requirements::{producer, requirements};

/// Minerals a worker brings in per frame.
const MINERALS_PER_FRAME: f64 = 0.050;
/// Gas a worker on gas brings in per frame.
const GAS_PER_FRAME: f64 = 0.036;
/// Workers a base can use on minerals.
const MINERS_PER_BASE: u32 = 18;
/// Workers on each gas building.
const WORKERS_PER_GAS: u32 = 3;
/// Minerals at the start of a game.
const START_MINERALS: f64 = 50.0;
/// Workers at the start of a game.
const START_WORKERS: usize = 4;
/// Supply used at the start, in half units.
const START_SUPPLY_X2: i32 = 8;
/// Supply cap (200), in half units.
const MAX_SUPPLY_X2: i32 = 400;
/// Longest wait for one step before giving up on it, in frames.
const MAX_WAIT: u32 = 40_000;
/// Frames from a worker's birth to its first minerals at the Nexus: the walk
/// to the patch, the mining and the way back (fitted to the 6th Probe at 0:15).
const FIRST_TRIP_FRAMES: u32 = 100;
/// The walk of the worker that builds next to the main base (0.8 s).
const WALK_NEAR_FRAMES: u32 = 19;
/// Its walk to the natural expansion on a two-player map (8 s).
const WALK_NATURAL_FRAMES: u32 = 8 * 1000 / MS_PER_FRAME;
/// A worker sent to the natural leaves up to 2 s before the previous step, so
/// it is there when the minerals are.
const LEAVE_EARLY_FRAMES: u32 = 2 * 1000 / MS_PER_FRAME;
/// A scout leaves this long after the step before it.
const SCOUT_AFTER_FRAMES: u32 = 1000 / MS_PER_FRAME;

/// Frames of a line of steps of a race, in order.
pub fn frames(steps: &[Step], race: Race) -> Vec<u32> {
    let mut sim = Simulation::new(race);
    steps.iter().map(|step| sim.place(step)).collect()
}

/// Puts each step of a line at its frame.
fn retime_steps(steps: &mut [Step], race: Race) {
    let frames = frames(steps, race);
    for (step, frame) in steps.iter_mut().zip(frames) {
        step.frame = frame;
    }
}

impl BoFile {
    /// Works out the moment of every step again from the game's costs and
    /// times, for build orders written by hand: the main line, the opponent
    /// and each variation. The steps keep their order; supply is worked out
    /// again too.
    pub fn retime(&mut self) {
        let race = self.race();
        retime_steps(&mut self.steps, race);
        if let Some(o) = &mut self.opponent {
            let race = o.race();
            retime_steps(&mut o.steps, race);
        }
        // Parents come before their variations, so each line is built from
        // lines already worked out.
        let mut order: Vec<usize> = (0..self.variations.len()).collect();
        order.sort_by_key(|&i| self.variations[i].id.matches('.').count());
        for i in order {
            self.retime_variation(i);
        }
        self.recompute_supply();
    }

    /// Works out the moment and the supply of a variation's own steps, and of
    /// its opponent's.
    fn retime_variation(&mut self, i: usize) {
        let id = self.variations[i].id.clone();
        let shared = self.shared_steps(&id).min(self.line(self.variations[i].parent()).len());
        let whole = retimed(self.line(Some(&id)), self.race());
        let opponent_race = self.opponent_race();
        let variation = &mut self.variations[i];
        for (step, done) in variation.steps.iter_mut().zip(whole.into_iter().skip(shared)) {
            step.frame = done.frame;
            if !step.manual_supply {
                step.supply_x2 = done.supply_x2;
                step.cap_x2 = done.cap_x2;
            }
        }
        variation.opponent_steps = retimed(std::mem::take(&mut variation.opponent_steps), opponent_race);
    }
}

/// A line of its own with its moments and supply worked out.
fn retimed(steps: Vec<Step>, race: Race) -> Vec<Step> {
    let mut file = BoFile::from_steps(race, steps);
    retime_steps(&mut file.steps, race);
    file.recompute_supply();
    file.steps
}

/// What an item takes.
#[derive(Debug, Clone, Copy, Default)]
struct Cost {
    minerals: f64,
    gas: f64,
    supply_x2: u16,
    /// Production time, in frames.
    time: u32,
}

impl Cost {
    fn of(item: Item, level: u8) -> Cost {
        let cost = match item {
            Item::Unit(id) | Item::Building(id) => data::unit(id).map(|d| Cost {
                minerals: d.minerals.into(),
                gas: d.gas.into(),
                supply_x2: d.supply_x2,
                time: data::total_time(id),
            }),
            Item::Tech(id) => {
                data::tech(id).map(|d| Cost { minerals: d.cost.into(), gas: d.cost.into(), supply_x2: 0, time: d.time.into() })
            }
            Item::Upgrade(id) => data::upgrade(id).map(|d| Cost {
                minerals: d.cost_at(level).into(),
                gas: d.gas_at(level).into(),
                supply_x2: 0,
                time: d.time_at(level).into(),
            }),
            Item::Scout => None,
        };
        cost.unwrap_or_default()
    }
}

/// The unit is morphed from a larva.
fn needs_larva(item: Item, race: Race) -> bool {
    race == Race::Zerg && matches!(item, Item::Unit(id) if !matches!(id, UnitType::LURKER | UnitType::GUARDIAN | UnitType::DEVOURER))
}

/// What makes a unit, and can make only one at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Producer {
    /// Any town hall, for a worker.
    TownHall,
    Building(Item),
}

/// A worker away building.
#[derive(Debug, Clone, Copy)]
struct Trip {
    from: u32,
    until: u32,
}

/// A town hall: a Hatchery also holds larvae.
#[derive(Debug, Clone, Copy)]
struct TownHall {
    /// Frame it is finished.
    done: u32,
    larvae: u32,
    /// Frame the next larva counts from.
    since: u32,
}

/// A supply building or an Overlord.
#[derive(Debug, Clone, Copy)]
struct Provider {
    done: u32,
    supply_x2: u16,
}

/// A step already placed.
#[derive(Debug, Clone, Copy)]
struct Placed {
    item: Item,
    level: u8,
    /// Frame it starts.
    at: u32,
    /// Production time, in frames.
    time: u32,
}

/// A producer at work.
#[derive(Debug, Clone, Copy)]
struct Busy {
    producer: Producer,
    until: u32,
}

/// How many of these there are.
fn count<T>(items: impl Iterator<Item = T>) -> u32 {
    items.map(|_| 1).sum()
}

/// The game as the steps so far leave it.
struct Simulation {
    race: Race,
    frame: u32,
    minerals: f64,
    gas: f64,
    /// Frames from which each worker brings minerals.
    workers: Vec<u32>,
    away: Vec<Trip>,
    supply_x2: i32,
    providers: Vec<Provider>,
    halls: Vec<TownHall>,
    /// Frame each gas building is finished.
    gas_buildings: Vec<u32>,
    placed: Vec<Placed>,
    busy: Vec<Busy>,
}

impl Simulation {
    fn new(race: Race) -> Self {
        Simulation {
            race,
            frame: 0,
            minerals: START_MINERALS,
            gas: 0.0,
            workers: vec![FIRST_TRIP_FRAMES; START_WORKERS],
            away: Vec::new(),
            supply_x2: START_SUPPLY_X2,
            providers: Vec::new(),
            halls: vec![TownHall { done: 0, larvae: MAX_LARVA, since: 0 }],
            gas_buildings: Vec::new(),
            placed: Vec::new(),
            busy: Vec::new(),
        }
    }

    fn cap_x2(&self) -> i32 {
        let built: i32 = self.providers.iter().filter(|p| p.done <= self.frame).map(|p| i32::from(p.supply_x2)).sum();
        (i32::from(data::start_supply_cap_x2(self.race)) + built).min(MAX_SUPPLY_X2)
    }

    /// Larvae ready now, counted up to this frame.
    fn larvae_now(&mut self) -> u32 {
        let now = self.frame;
        let mut total = 0;
        for hall in self.halls.iter_mut().filter(|h| h.done <= now) {
            if hall.larvae >= MAX_LARVA {
                hall.since = now;
            } else {
                let born = (now - hall.since) / LARVA_FRAMES;
                hall.larvae = (hall.larvae + born).min(MAX_LARVA);
                hall.since = if hall.larvae >= MAX_LARVA { now } else { hall.since + born * LARVA_FRAMES };
            }
            total += hall.larvae;
        }
        total
    }

    fn take_larva(&mut self) {
        let now = self.frame;
        if let Some(hall) = self.halls.iter_mut().find(|h| h.done <= now && h.larvae > 0) {
            if hall.larvae == MAX_LARVA {
                hall.since = now;
            }
            hall.larvae -= 1;
        }
    }

    /// One frame of mining.
    fn tick(&mut self) {
        let now = self.frame;
        let bases = count(self.halls.iter().filter(|h| h.done <= now)).max(1);
        let gas_buildings = count(self.gas_buildings.iter().filter(|&&done| done <= now));
        let away = count(self.away.iter().filter(|t| t.from <= now && now < t.until));
        let workers = count(self.workers.iter().filter(|&&from| from <= now)).saturating_sub(away);
        let on_gas = (gas_buildings * WORKERS_PER_GAS).min(workers.saturating_sub(1));
        let mining = (workers - on_gas).min(MINERS_PER_BASE * bases);
        self.minerals += f64::from(mining) * MINERALS_PER_FRAME;
        self.gas += f64::from(on_gas) * GAS_PER_FRAME;
        self.frame += 1;
    }

    /// The anchor of a step is met at this frame.
    fn anchor_met(&self, anchor: Option<Anchor>) -> bool {
        // An item the steps before never order is not waited for.
        let done = |item: Item, level: u8, percent: u32| {
            let placed = self.placed.iter().rev().find(|p| p.item == item && (p.level == level || level == 0));
            placed.is_none_or(|p| self.frame >= p.at + p.time * percent / 100)
        };
        match anchor {
            None => true,
            Some(Anchor::Done(item, level)) => done(item, level, 100),
            Some(Anchor::Percent(percent, item, level)) => done(item, level, percent.into()),
            Some(Anchor::Gas(n)) => self.gas >= f64::from(n),
            Some(Anchor::Minerals(n)) => self.minerals >= f64::from(n),
        }
    }

    /// Every requirement the build order makes has finished.
    fn requirements_met(&self, needs: &[Item]) -> bool {
        needs.iter().all(|&need| {
            let mut made = self.placed.iter().filter(|p| p.item == need).peekable();
            made.peek().is_none() || made.any(|p| p.at + p.time <= self.frame)
        })
    }

    /// What has to be free to make this item, if anything.
    fn producer(&self, item: Item) -> Option<Producer> {
        if self.race == Race::Zerg {
            None
        } else if item == Item::Unit(data::worker(self.race)) {
            Some(Producer::TownHall)
        } else {
            producer(item).map(Producer::Building)
        }
    }

    /// One of these producers has nothing to do.
    fn is_free(&self, producer: Producer) -> bool {
        let ready = match producer {
            Producer::TownHall => self.halls.iter().filter(|h| h.done <= self.frame).count(),
            Producer::Building(building) => {
                // A build order that never makes the building is not held back by it.
                if !self.placed.iter().any(|p| p.item == building) {
                    return true;
                }
                self.placed.iter().filter(|p| p.item == building && p.at + p.time <= self.frame).count()
            }
        };
        self.busy.iter().filter(|b| b.producer == producer && b.until > self.frame).count() < ready
    }

    /// Frames from the order before this one until the step can start: the
    /// walk of the worker that builds or scouts.
    fn walk(step: &Step) -> u32 {
        match step.item {
            // A worker that just placed a building goes on to scout a second later.
            Item::Scout => SCOUT_AFTER_FRAMES,
            // A Protoss or Terran worker walks to the site: it leaves after
            // the previous step and stops mining on the way.
            Item::Building(id) if matches!(data::finish(id), data::Finish::WarpIn | data::Finish::Construction) => {
                if step.note.to_lowercase().contains("natural") { WALK_NATURAL_FRAMES } else { WALK_NEAR_FRAMES }
            }
            _ => 0,
        }
    }

    /// Places one step and returns its frame.
    fn place(&mut self, step: &Step) -> u32 {
        let cost = Cost::of(step.item, step.level);
        let needs = requirements(step.item);
        let producer = self.producer(step.item);
        let larva = needs_larva(step.item, self.race);
        let delta = supply_delta(step.item, self.race);
        let walk = Self::walk(step);
        let early = if walk == WALK_NATURAL_FRAMES { LEAVE_EARLY_FRAMES } else { 0 };
        let earliest = self.placed.last().map_or(0, |p| p.at).saturating_sub(early) + walk;
        for _ in 0..=MAX_WAIT {
            let ready = self.frame >= earliest
                && self.anchor_met(step.anchor)
                && self.requirements_met(needs)
                && producer.is_none_or(|p| self.is_free(p))
                && self.minerals >= cost.minerals
                && self.gas >= cost.gas
                && (cost.supply_x2 == 0 || self.supply_x2 + delta <= self.cap_x2())
                && (!larva || self.larvae_now() > 0);
            if ready {
                break;
            }
            self.tick();
        }
        let at = self.frame;
        if walk > 0 && step.item != Item::Scout {
            // Minerals it did not bring while walking there, and its way back
            // (a Terran worker stays until the building is done).
            self.minerals -= f64::from(walk) * MINERALS_PER_FRAME;
            let back = if self.race == Race::Terran { cost.time + walk } else { walk };
            self.away.push(Trip { from: at, until: at + back });
        }
        self.minerals -= cost.minerals;
        self.gas -= cost.gas;
        if larva {
            self.take_larva();
        }
        self.supply_x2 += delta;
        if let Some(producer) = producer {
            self.busy.push(Busy { producer, until: at + cost.time + data::NEXT_IN_QUEUE_FRAMES });
        }
        // A Drone becomes the building it makes.
        if self.race == Race::Zerg && matches!(step.item, Item::Building(_)) && delta < 0 && !self.workers.is_empty() {
            self.workers.remove(0);
        }
        if let Item::Unit(id) | Item::Building(id) = step.item {
            self.add(id, at + cost.time);
        }
        self.placed.push(Placed { item: step.item, level: step.level, at, time: cost.time });
        at
    }

    /// Adds what a unit or building gives once it is `done`.
    fn add(&mut self, id: UnitType, done: u32) {
        if id == data::worker(self.race) {
            self.workers.push(done + FIRST_TRIP_FRAMES);
        }
        if let Some(d) = data::unit(id)
            && d.provides_x2 > 0
        {
            self.providers.push(Provider { done, supply_x2: d.provides_x2 });
        }
        match id {
            UnitType::COMMAND_CENTER | UnitType::NEXUS => self.halls.push(TownHall { done, larvae: 0, since: done }),
            UnitType::HATCHERY => self.halls.push(TownHall { done, larvae: 1, since: done }),
            UnitType::REFINERY | UnitType::EXTRACTOR | UnitType::ASSIMILATOR => self.gas_buildings.push(done),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(item: Item) -> Step {
        Step::new(0, item, 0)
    }

    #[test]
    fn a_nine_pool_takes_shape() {
        let drone = Item::Unit(UnitType::DRONE);
        let mut steps: Vec<Step> = (0..5).map(|_| step(drone)).collect();
        steps.push(step(Item::Building(UnitType::SPAWNING_POOL)));
        steps.push(step(drone));
        steps.push(step(Item::Unit(UnitType::OVERLORD)));
        let mut ling = step(Item::Unit(UnitType::ZERGLING));
        ling.anchor = Some(Anchor::Done(Item::Building(UnitType::SPAWNING_POOL), 0));
        steps.push(ling);
        let f = frames(&steps, Race::Zerg);
        // In order, the Pool after the Drones, the Zerglings once it is done.
        assert!(f.windows(2).all(|w| w[0] <= w[1]), "{f:?}");
        assert_eq!(f[8], f[5] + 1200);
        assert!((800..1800).contains(&f[5]), "Pool at {}", f[5]);
    }

    #[test]
    fn supply_and_gas_wait() {
        // A tenth Probe waits for the Pylon; a Cybernetics Core research waits for gas.
        let mut steps: Vec<Step> = (0..5).map(|_| step(Item::Unit(UnitType::PROBE))).collect();
        steps.push(step(Item::Building(UnitType::PYLON)));
        steps.push(step(Item::Unit(UnitType::PROBE)));
        let f = frames(&steps, Race::Protoss);
        assert!(f[6] >= f[5] + 450, "{f:?}");
        let mut gas = step(Item::Unit(UnitType::PROBE));
        gas.anchor = Some(Anchor::Gas(100));
        let g = frames(&[step(Item::Building(UnitType::ASSIMILATOR)), gas], Race::Protoss);
        assert!(g[1] > g[0] + 600, "{g:?}");
    }

    #[test]
    fn one_nexus_trains_one_probe_at_a_time() {
        // Enough minerals waiting: the Probes still come one Nexus build time apart.
        let mut wait = step(Item::Unit(UnitType::PROBE));
        wait.anchor = Some(Anchor::Minerals(400));
        let steps = [wait, step(Item::Unit(UnitType::PROBE)), step(Item::Unit(UnitType::PROBE))];
        let f = frames(&steps, Race::Protoss);
        let probe = data::unit(UnitType::PROBE).map_or(0, |d| u32::from(d.time));
        let probe = probe + data::UNIT_FINISH_FRAMES + data::NEXT_IN_QUEUE_FRAMES;
        assert!(f[1] >= f[0] + probe && f[2] >= f[1] + probe, "{f:?}");
    }
}
