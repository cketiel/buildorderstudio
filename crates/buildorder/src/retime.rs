//! Works out the moment of each step of a build order written by hand, from
//! the game's costs and production times (see `docs/FILE-FORMATS.md`).
//!
//! The steps keep their order. Each one is placed at the first frame, not
//! before the step above it, when the player can pay for it, has the supply,
//! has a larva (Zerg), has finished what the item requires (a Sunken Colony
//! its Creep Colony, a Hydralisk the Hydralisk Den) and has what its anchor
//! waits for (`@done`, `@pct`, `@gas`, `@min`). Workers are made one after the other as the steps say,
//! and a gas building, once finished, takes three workers. The result is an
//! estimate that keeps the steps in order; a replay gives the exact times.

use replay::build_order::Item;
use replay::data;
use replay::header::Race;

use crate::bo::{self, Anchor, Step};

/// Minerals a worker brings in per frame, and gas per worker on gas.
const MINERALS_PER_FRAME: f64 = 0.050;
const GAS_PER_FRAME: f64 = 0.036;
/// Workers a base can use on minerals, and on each gas building.
const MINERS_PER_BASE: u32 = 18;
const ON_GAS: u32 = 3;
/// Frames a Hatchery takes to make a larva, and how many it holds.
const LARVA_FRAMES: u32 = 342;
const MAX_LARVAE: u32 = 3;
/// Longest wait for one step before giving up on it.
const MAX_WAIT: u32 = 40_000;
/// Frames from a worker's birth to its first minerals at the Nexus: the walk
/// to the patch, the mining and the way back (fitted to the 6th Probe at 0:15).
const FIRST_TRIP_FRAMES: u32 = 100;
/// The walk of the worker that builds: next to the main (0.8 s) or to the
/// natural (8 s, from the main to the natural on a two-player map).
const WALK_NEAR_FRAMES: u32 = 19;
const WALK_NATURAL_FRAMES: u32 = 8 * 1000 / 42;
/// A worker sent to the natural leaves up to 2 s before the previous step,
/// so it is there when the minerals are.
/// A scout leaves this long after the step before it.
const SCOUT_AFTER_FRAMES: u32 = 1000 / 42;
const LEAVE_EARLY_FRAMES: u32 = 2 * 1000 / 42;

const HATCHERY: u16 = 131;
const LAIR: u16 = 132;
const HIVE: u16 = 133;
const GAS_BUILDINGS: [u16; 3] = [110, 149, 157];
const TOWN_HALLS: [u16; 5] = [106, 131, 154, 132, 133];

/// Cost (minerals, gas), supply taken (half units) and production time of an item.
fn cost(item: Item, level: u8) -> (u32, u32, u16, u32) {
    match item {
        Item::Unit(id) | Item::Building(id) => {
            data::unit(id).map_or((0, 0, 0, 0), |d| (d.minerals as u32, d.gas as u32, d.supply_x2, data::total_time(id)))
        }
        Item::Tech(id) => data::tech(id).map_or((0, 0, 0, 0), |d| (d.cost as u32, d.cost as u32, 0, d.time as u32)),
        Item::Upgrade(id) => data::upgrade(id).map_or((0, 0, 0, 0), |d| {
            let c = d.cost_at(level) as u32;
            (c, c, 0, d.time_at(level) as u32)
        }),
        Item::Scout => (0, 0, 0, 0),
    }
}

/// What an item needs finished first, by the game's names. A requirement the
/// build order never makes is not waited for.
const REQUIRES: &[(&str, &[&str])] = &[
    ("Zergling", &["Spawning Pool"]),
    ("Hydralisk", &["Hydralisk Den"]),
    ("Mutalisk", &["Spire"]),
    ("Scourge", &["Spire"]),
    ("Lurker", &["Lurker Aspect"]),
    ("Lair", &["Spawning Pool"]),
    ("Hydralisk Den", &["Spawning Pool"]),
    ("Sunken Colony", &["Creep Colony", "Spawning Pool"]),
    ("Spore Colony", &["Creep Colony", "Evolution Chamber"]),
    ("Spire", &["Lair"]),
    ("Queen's Nest", &["Lair"]),
    ("Hive", &["Queen's Nest"]),
    ("Metabolic Boost", &["Spawning Pool"]),
    ("Muscular Augments", &["Hydralisk Den"]),
    ("Grooved Spines", &["Hydralisk Den"]),
    ("Lurker Aspect", &["Lair", "Hydralisk Den"]),
    ("Pneumatized Carapace", &["Lair"]),
    ("Ventral Sacs", &["Lair"]),
    ("Antennae", &["Lair"]),
    ("Zerg Carapace", &["Evolution Chamber"]),
    ("Zerg Missile Attacks", &["Evolution Chamber"]),
    ("Zerg Melee Attacks", &["Evolution Chamber"]),
    ("Zerg Flyer Carapace", &["Spire"]),
    ("Zerg Flyer Attacks", &["Spire"]),
    ("Gateway", &["Pylon"]),
    ("Forge", &["Pylon"]),
    ("Photon Cannon", &["Forge"]),
    ("Cybernetics Core", &["Gateway"]),
    ("Zealot", &["Gateway"]),
    ("Dragoon", &["Cybernetics Core"]),
    ("Stargate", &["Cybernetics Core"]),
    ("Corsair", &["Stargate"]),
    ("Citadel of Adun", &["Cybernetics Core"]),
    ("Leg Enhancements", &["Citadel of Adun"]),
    ("Templar Archives", &["Citadel of Adun"]),
    ("High Templar", &["Templar Archives"]),
    ("Dark Templar", &["Templar Archives"]),
    ("Psionic Storm", &["Templar Archives"]),
    ("Robotics Facility", &["Cybernetics Core"]),
    ("Shuttle", &["Robotics Facility"]),
    ("Reaver", &["Robotics Facility"]),
    ("Protoss Ground Weapons", &["Forge"]),
    ("Singularity Charge", &["Cybernetics Core"]),
    ("Barracks", &["Supply Depot"]),
    ("Marine", &["Barracks"]),
    ("Factory", &["Barracks"]),
    ("Academy", &["Barracks"]),
    ("Bunker", &["Barracks"]),
    ("Firebat", &["Academy"]),
    ("Medic", &["Academy"]),
    ("Comsat Station", &["Academy"]),
    ("Missile Turret", &["Engineering Bay"]),
    ("Machine Shop", &["Factory"]),
    ("Siege Tank", &["Machine Shop"]),
    ("Armory", &["Factory"]),
    ("Goliath", &["Armory"]),
    ("Starport", &["Factory"]),
    ("Control Tower", &["Starport"]),
    ("Science Facility", &["Starport"]),
    ("Science Vessel", &["Science Facility", "Control Tower"]),
    ("Stim Packs", &["Academy"]),
    ("U-238 Shells", &["Academy"]),
    ("Spider Mines", &["Machine Shop"]),
    ("Tank Siege Mode", &["Machine Shop"]),
    ("Ion Thrusters", &["Machine Shop"]),
    ("Terran Infantry Weapons", &["Engineering Bay"]),
    ("Terran Infantry Armor", &["Engineering Bay"]),
    ("Vulture", &["Factory"]),
    ("Wraith", &["Starport"]),
    ("Dropship", &["Control Tower"]),
    ("Valkyrie", &["Control Tower", "Armory"]),
    ("Irradiate", &["Science Facility"]),
    ("Charon Boosters", &["Machine Shop", "Armory"]),
    ("Terran Vehicle Weapons", &["Armory"]),
    ("Terran Vehicle Plating", &["Armory"]),
];

/// The building that trains a unit (not Zerg: larvae do), by the game's names.
const PRODUCED_BY: &[(&str, &str)] = &[
    ("Zealot", "Gateway"),
    ("Dragoon", "Gateway"),
    ("High Templar", "Gateway"),
    ("Dark Templar", "Gateway"),
    ("Corsair", "Stargate"),
    ("Scout", "Stargate"),
    ("Carrier", "Stargate"),
    ("Arbiter", "Stargate"),
    ("Shuttle", "Robotics Facility"),
    ("Reaver", "Robotics Facility"),
    ("Observer", "Robotics Facility"),
    ("Marine", "Barracks"),
    ("Firebat", "Barracks"),
    ("Medic", "Barracks"),
    ("Vulture", "Factory"),
    ("Siege Tank", "Factory"),
    ("Goliath", "Factory"),
    ("Ghost", "Barracks"),
    ("Wraith", "Starport"),
    ("Dropship", "Starport"),
    ("Science Vessel", "Starport"),
    ("Valkyrie", "Starport"),
];

/// The building that trains this unit, if one does.
fn producer(item: Item) -> Option<Item> {
    let name = bo::item_name(item, 0);
    PRODUCED_BY.iter().find(|p| p.0 == name).and_then(|p| bo::item_from_name(p.1)).map(|x| x.0)
}

/// The items that must be finished before this one.
fn requirements(item: Item) -> Vec<Item> {
    let name = bo::item_name(item, 0);
    let name = name.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
    REQUIRES.iter().find(|r| r.0 == name).map_or_else(Vec::new, |r| r.1.iter().filter_map(|n| bo::item_from_name(n).map(|x| x.0)).collect())
}

/// The unit is morphed from a larva.
fn needs_larva(item: Item, race: Race) -> bool {
    race == Race::Zerg && matches!(item, Item::Unit(id) if !matches!(id, 103 | 44 | 62))
}

struct Sim {
    race: Race,
    frame: u32,
    minerals: f64,
    gas: f64,
    /// Frames from which each worker brings minerals.
    workers: Vec<u32>,
    /// Workers away building: (from, until).
    away: Vec<(u32, u32)>,
    supply_x2: i32,
    /// Supply providers: (done frame, supply in half units).
    providers: Vec<(u32, u16)>,
    /// Town halls: done frame. Gas buildings: done frame.
    halls: Vec<u32>,
    gas_buildings: Vec<u32>,
    /// Larvae of each Hatchery: (frame counted from, larvae).
    larvae: Vec<(u32, u32)>,
    /// Steps placed so far: (item, level, start frame, production time).
    placed: Vec<(Item, u8, u32, u32)>,
    /// What each producer is busy with: (producer, busy until). A town hall
    /// training a worker is `None`.
    busy: Vec<(Option<Item>, u32)>,
}

impl Sim {
    fn new(race: Race) -> Sim {
        Sim {
            race,
            frame: 0,
            minerals: 50.0,
            gas: 0.0,
            workers: vec![FIRST_TRIP_FRAMES; 4],
            away: Vec::new(),
            supply_x2: 8,
            providers: Vec::new(),
            halls: vec![0],
            gas_buildings: Vec::new(),
            larvae: vec![(0, MAX_LARVAE)],
            placed: Vec::new(),
            busy: Vec::new(),
        }
    }

    fn cap_x2(&self) -> i32 {
        let built: u32 = self.providers.iter().filter(|&&(done, _)| done <= self.frame).map(|&(_, p)| p as u32).sum();
        (data::start_supply_cap_x2(self.race) as u32 + built).min(400) as i32
    }

    /// Larvae ready now at each Hatchery, counted up to this frame.
    fn larvae_now(&mut self) -> u32 {
        let now = self.frame;
        let mut total = 0;
        for (i, &done) in self.halls.iter().enumerate() {
            if done > now || i >= self.larvae.len() {
                continue;
            }
            let (from, n) = &mut self.larvae[i];
            if *n >= MAX_LARVAE {
                *from = now;
            } else {
                let made = (now - *from) / LARVA_FRAMES;
                *n = (*n + made).min(MAX_LARVAE);
                *from += made * LARVA_FRAMES;
                if *n >= MAX_LARVAE {
                    *from = now;
                }
            }
            total += *n;
        }
        total
    }

    fn take_larva(&mut self) {
        let now = self.frame;
        for (i, &done) in self.halls.iter().enumerate() {
            if done <= now && self.larvae[i].1 > 0 {
                if self.larvae[i].1 == MAX_LARVAE {
                    self.larvae[i].0 = now;
                }
                self.larvae[i].1 -= 1;
                return;
            }
        }
    }

    /// One frame of mining.
    fn tick(&mut self) {
        let bases = self.halls.iter().filter(|&&d| d <= self.frame).count().max(1) as u32;
        let ready_gas = self.gas_buildings.iter().filter(|&&d| d <= self.frame).count() as u32;
        let now = self.frame;
        let away = self.away.iter().filter(|&&(a, b)| a <= now && now < b).count() as u32;
        let workers = (self.workers.iter().filter(|&&w| w <= now).count() as u32).saturating_sub(away);
        let on_gas = (ready_gas * ON_GAS).min(workers.saturating_sub(1));
        let mining = (workers - on_gas).min(MINERS_PER_BASE * bases);
        self.minerals += mining as f64 * MINERALS_PER_FRAME;
        self.gas += on_gas as f64 * GAS_PER_FRAME;
        self.frame += 1;
    }

    /// The anchor of a step is met at this frame.
    fn anchor_met(&self, anchor: Option<Anchor>) -> bool {
        let done_at = |item: Item, level: u8, pct: u32| {
            self.placed.iter().rev().find(|p| p.0 == item && (p.1 == level || level == 0)).map(|p| p.2 + p.3 * pct / 100)
        };
        match anchor {
            None => true,
            Some(Anchor::Done(item, level)) => done_at(item, level, 100).is_none_or(|f| self.frame >= f),
            Some(Anchor::Percent(pct, item, level)) => done_at(item, level, pct as u32).is_none_or(|f| self.frame >= f),
            Some(Anchor::Gas(n)) => self.gas >= n as f64,
            Some(Anchor::Minerals(n)) => self.minerals >= n as f64,
        }
    }

    /// Every requirement the build order makes has finished.
    fn requirements_met(&self, needs: &[Item]) -> bool {
        needs.iter().all(|&need| {
            let mut made = self.placed.iter().filter(|p| p.0 == need).peekable();
            made.peek().is_none() || made.any(|p| p.2 + p.3 <= self.frame)
        })
    }

    /// A producer is free for this unit: a town hall for a worker (not Zerg),
    /// the building that trains it, or none needed.
    fn producer_free(&self, made_by: Option<Option<Item>>) -> bool {
        let Some(by) = made_by else { return true };
        let ready = match by {
            None => self.halls.iter().filter(|&&d| d <= self.frame).count(),
            Some(b) => {
                let n = self.placed.iter().filter(|p| p.0 == b && p.2 + p.3 <= self.frame).count();
                // A build order that never makes the building is not held back by it.
                if !self.placed.iter().any(|p| p.0 == b) {
                    return true;
                }
                n
            }
        };
        self.busy.iter().filter(|&&(p, until)| p == by && until > self.frame).count() < ready
    }

    /// Places one step and returns its frame.
    fn place(&mut self, st: &Step) -> u32 {
        let (m, g, supply, time) = cost(st.item, st.level);
        let needs = requirements(st.item);
        let worker = matches!(st.item, Item::Unit(id) if id == data::worker(self.race));
        let made_by = if self.race == Race::Zerg {
            None
        } else if worker {
            Some(None)
        } else {
            producer(st.item).map(Some)
        };
        let larva = needs_larva(st.item, self.race);
        let delta = bo::supply_delta(st.item, self.race);
        // A Protoss or Terran worker walks to the site: it leaves after the
        // previous step and stops mining on the way.
        let walk = match st.item {
            Item::Building(id) if matches!(data::finish(id), data::Finish::WarpIn | data::Finish::Construction) => {
                if st.note.to_lowercase().contains("natural") { WALK_NATURAL_FRAMES } else { WALK_NEAR_FRAMES }
            }
            _ => 0,
        };
        // A worker that just placed a building goes on to scout a second later.
        let walk = if st.item == Item::Scout { SCOUT_AFTER_FRAMES } else { walk };
        let early = if walk == WALK_NATURAL_FRAMES { LEAVE_EARLY_FRAMES } else { 0 };
        let earliest = self.placed.last().map_or(0, |p| p.2).saturating_sub(early) + walk;
        let mut waited = 0;
        loop {
            let ok = self.frame >= earliest
                && self.anchor_met(st.anchor)
                && self.requirements_met(&needs)
                && self.producer_free(made_by)
                && self.minerals >= m as f64
                && self.gas >= g as f64
                && (supply == 0 || self.supply_x2 + delta <= self.cap_x2())
                && (!larva || self.larvae_now() > 0);
            if ok || waited > MAX_WAIT {
                break;
            }
            self.tick();
            waited += 1;
        }
        let at = self.frame;
        if walk > 0 && st.item != Item::Scout {
            // Minerals it did not bring while walking there, and its way back
            // (a Terran worker stays until the building is done).
            self.minerals -= walk as f64 * MINERALS_PER_FRAME;
            let back = if self.race == Race::Terran { time + walk } else { walk };
            self.away.push((at, at + back));
        }
        self.minerals -= m as f64;
        self.gas -= g as f64;
        if larva {
            self.take_larva();
        }
        self.supply_x2 += delta;
        if let Some(by) = made_by {
            self.busy.push((by, at + time + data::NEXT_IN_QUEUE_FRAMES));
        }
        if let Item::Unit(id) | Item::Building(id) = st.item {
            if id == data::worker(self.race) {
                self.workers.push(at + time + FIRST_TRIP_FRAMES);
            }
            // A Drone becomes the building it makes.
            if self.race == Race::Zerg && delta < 0 && !self.workers.is_empty() {
                self.workers.remove(0);
            }
            if let Some(d) = data::unit(id)
                && d.provides_x2 > 0
            {
                self.providers.push((at + time, d.provides_x2));
            }
            if TOWN_HALLS.contains(&id) && !matches!(id, LAIR | HIVE) {
                self.halls.push(at + time);
                self.larvae.push((at + time, if id == HATCHERY { 1 } else { 0 }));
            }
            if GAS_BUILDINGS.contains(&id) {
                self.gas_buildings.push(at + time);
            }
        }
        self.placed.push((st.item, st.level, at, time));
        at
    }
}

/// Frames of a line of steps of a race, in order.
pub fn frames(steps: &[Step], race: Race) -> Vec<u32> {
    let mut sim = Sim::new(race);
    steps.iter().map(|st| sim.place(st)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(item: Item) -> Step {
        Step::new(0, item, 0)
    }

    #[test]
    fn a_nine_pool_takes_shape() {
        let drone = Item::Unit(41);
        let mut steps: Vec<Step> = (0..5).map(|_| step(drone)).collect();
        steps.push(step(Item::Building(142)));
        steps.push(step(drone));
        steps.push(step(Item::Unit(42)));
        let mut ling = step(Item::Unit(37));
        ling.anchor = Some(Anchor::Done(Item::Building(142), 0));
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
        let mut steps: Vec<Step> = (0..5).map(|_| step(Item::Unit(64))).collect();
        steps.push(step(Item::Building(156)));
        steps.push(step(Item::Unit(64)));
        let f = frames(&steps, Race::Protoss);
        assert!(f[6] >= f[5] + 450, "{f:?}");
        let mut gas = step(Item::Unit(64));
        gas.anchor = Some(Anchor::Gas(100));
        let g = frames(&[step(Item::Building(157)), gas], Race::Protoss);
        assert!(g[1] > g[0] + 600, "{g:?}");
    }

    #[test]
    fn one_nexus_trains_one_probe_at_a_time() {
        // Enough minerals waiting: the Probes still come one Nexus build time apart.
        let mut wait = step(Item::Unit(64));
        wait.anchor = Some(Anchor::Minerals(400));
        let steps = [wait, step(Item::Unit(64)), step(Item::Unit(64))];
        let f = frames(&steps, Race::Protoss);
        let probe = data::unit(64).map_or(0, |d| d.time as u32);
        let probe = probe + data::UNIT_FINISH_FRAMES + data::NEXT_IN_QUEUE_FRAMES;
        assert!(f[1] >= f[0] + probe && f[2] >= f[1] + probe, "{f:?}");
    }
}
