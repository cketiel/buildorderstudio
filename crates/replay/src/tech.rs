//! The tech tree: what each unit, building, tech and upgrade needs, and a
//! check of a build order against it.
//!
//! The rules follow Brood War as BWAPI describes it (`UnitType::whatBuilds`,
//! `requiredUnits`, `TechType::whatResearches`, `UpgradeType::whatsRequired`),
//! written here as data. A requirement must be finished at the moment of the
//! order; a building that was lost stops counting once it is gone.

use crate::build_order::{Event, Item, Status};
use crate::header::Race;

// Unit and building IDs used by the rules.
const MARINE: u16 = 0;
const HYDRALISK: u16 = 38;
const MUTALISK: u16 = 43;
const HIGH_TEMPLAR: u16 = 67;
const DARK_TEMPLAR: u16 = 61;
const CC: u16 = 106;
const NUCLEAR_SILO: u16 = 108;
const BARRACKS: u16 = 111;
const ACADEMY: u16 = 112;
const FACTORY: u16 = 113;
const STARPORT: u16 = 114;
const CONTROL_TOWER: u16 = 115;
const SCIENCE_FACILITY: u16 = 116;
const COVERT_OPS: u16 = 117;
const PHYSICS_LAB: u16 = 118;
const MACHINE_SHOP: u16 = 120;
const ENGINEERING_BAY: u16 = 122;
const ARMORY: u16 = 123;
const HATCHERY: u16 = 131;
const LAIR: u16 = 132;
const HIVE: u16 = 133;
const HYDRALISK_DEN: u16 = 135;
const DEFILER_MOUND: u16 = 136;
const GREATER_SPIRE: u16 = 137;
const QUEENS_NEST: u16 = 138;
const EVOLUTION_CHAMBER: u16 = 139;
const ULTRALISK_CAVERN: u16 = 140;
const SPIRE: u16 = 141;
const SPAWNING_POOL: u16 = 142;
const CREEP_COLONY: u16 = 143;
const NEXUS: u16 = 154;
const ROBOTICS_FACILITY: u16 = 155;
const PYLON: u16 = 156;
const OBSERVATORY: u16 = 159;
const GATEWAY: u16 = 160;
const CITADEL: u16 = 163;
const CYBERNETICS_CORE: u16 = 164;
const TEMPLAR_ARCHIVES: u16 = 165;
const FORGE: u16 = 166;
const STARGATE: u16 = 167;
const FLEET_BEACON: u16 = 169;
const ARBITER_TRIBUNAL: u16 = 170;
const ROBOTICS_SUPPORT_BAY: u16 = 171;
const LURKER_ASPECT: u8 = 32;

/// What an item needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rule {
    /// Buildings (or units) that must be finished: the producer first.
    pub requires: &'static [u16],
    /// A tech that must be researched (the Lurker needs Lurker Aspect).
    pub tech: Option<u8>,
    /// What it morphs from or merges, and how many: used up by the order.
    pub from: Option<(u16, u8)>,
    /// A merge (Archon, Dark Archon): replays repeat merge orders, so the
    /// templars are required but not used up.
    pub merge: bool,
    /// The building an add-on attaches to: each one takes one free building.
    pub addon_of: Option<u16>,
}

const fn needs(requires: &'static [u16]) -> Rule {
    Rule { requires, tech: None, from: None, merge: false, addon_of: None }
}

const fn morph(from: u16, count: u8, requires: &'static [u16]) -> Rule {
    Rule { requires, tech: None, from: Some((from, count)), merge: false, addon_of: None }
}

const fn addon(parent: u16, requires: &'static [u16]) -> Rule {
    Rule { requires, tech: None, from: None, merge: false, addon_of: Some(parent) }
}

/// The rule of an item at an upgrade level (1–3; 0 for anything else).
pub fn rule(item: Item, level: u8) -> Rule {
    match item {
        Item::Unit(id) | Item::Building(id) => unit_rule(id),
        Item::Tech(id) => needs(tech_requires(id)),
        Item::Upgrade(id) => needs(upgrade_requires(id, level)),
        Item::Scout => needs(&[]),
    }
}

fn unit_rule(id: u16) -> Rule {
    match id {
        // Terran units.
        7 => needs(&[CC]),
        MARINE => needs(&[BARRACKS]),
        32 | 34 => needs(&[BARRACKS, ACADEMY]),
        1 => needs(&[BARRACKS, ACADEMY, COVERT_OPS]),
        2 => needs(&[FACTORY]),
        5 => needs(&[FACTORY, MACHINE_SHOP]),
        3 => needs(&[FACTORY, ARMORY]),
        8 => needs(&[STARPORT]),
        11 => needs(&[STARPORT, CONTROL_TOWER]),
        9 => needs(&[STARPORT, CONTROL_TOWER, SCIENCE_FACILITY]),
        12 => needs(&[STARPORT, CONTROL_TOWER, PHYSICS_LAB]),
        58 => needs(&[STARPORT, CONTROL_TOWER, ARMORY]),
        14 => needs(&[NUCLEAR_SILO]),
        // Terran buildings.
        BARRACKS | ENGINEERING_BAY => needs(&[CC]),
        ACADEMY | 125 | FACTORY => needs(&[BARRACKS]),
        124 => needs(&[ENGINEERING_BAY]),
        STARPORT | ARMORY => needs(&[FACTORY]),
        SCIENCE_FACILITY => needs(&[STARPORT]),
        107 => addon(CC, &[CC, ACADEMY]),
        NUCLEAR_SILO => addon(CC, &[CC, COVERT_OPS]),
        MACHINE_SHOP => addon(FACTORY, &[FACTORY]),
        CONTROL_TOWER => addon(STARPORT, &[STARPORT]),
        COVERT_OPS | PHYSICS_LAB => addon(SCIENCE_FACILITY, &[SCIENCE_FACILITY]),
        // Zerg units: from larva, so a Hatchery (or what it became).
        41 | 42 => needs(&[HATCHERY]),
        37 => needs(&[HATCHERY, SPAWNING_POOL]),
        HYDRALISK => needs(&[HATCHERY, HYDRALISK_DEN]),
        MUTALISK | 47 => needs(&[HATCHERY, SPIRE]),
        45 => needs(&[HATCHERY, QUEENS_NEST]),
        39 => needs(&[HATCHERY, ULTRALISK_CAVERN]),
        46 => needs(&[HATCHERY, DEFILER_MOUND]),
        103 => Rule { tech: Some(LURKER_ASPECT), ..morph(HYDRALISK, 1, &[]) },
        44 | 62 => morph(MUTALISK, 1, &[GREATER_SPIRE]),
        // Zerg buildings.
        SPAWNING_POOL | EVOLUTION_CHAMBER => needs(&[HATCHERY]),
        HYDRALISK_DEN => needs(&[SPAWNING_POOL]),
        SPIRE | QUEENS_NEST => needs(&[LAIR]),
        ULTRALISK_CAVERN | DEFILER_MOUND | 134 => needs(&[HIVE]),
        LAIR => morph(HATCHERY, 1, &[SPAWNING_POOL]),
        HIVE => morph(LAIR, 1, &[QUEENS_NEST]),
        146 => morph(CREEP_COLONY, 1, &[SPAWNING_POOL]),
        144 => morph(CREEP_COLONY, 1, &[EVOLUTION_CHAMBER]),
        GREATER_SPIRE => morph(SPIRE, 1, &[HIVE]),
        // Protoss units.
        64 => needs(&[NEXUS]),
        65 => needs(&[GATEWAY]),
        66 => needs(&[GATEWAY, CYBERNETICS_CORE]),
        HIGH_TEMPLAR | DARK_TEMPLAR => needs(&[GATEWAY, TEMPLAR_ARCHIVES]),
        68 => Rule { merge: true, ..morph(HIGH_TEMPLAR, 2, &[]) },
        63 => Rule { merge: true, ..morph(DARK_TEMPLAR, 2, &[]) },
        69 => needs(&[ROBOTICS_FACILITY]),
        83 => needs(&[ROBOTICS_FACILITY, ROBOTICS_SUPPORT_BAY]),
        84 => needs(&[ROBOTICS_FACILITY, OBSERVATORY]),
        70 | 60 => needs(&[STARGATE]),
        72 => needs(&[STARGATE, FLEET_BEACON]),
        71 => needs(&[STARGATE, ARBITER_TRIBUNAL]),
        // Protoss buildings: all but the Nexus, Pylon and Assimilator need power.
        GATEWAY | FORGE => needs(&[PYLON, NEXUS]),
        CYBERNETICS_CORE | 172 => needs(&[PYLON, GATEWAY]),
        162 => needs(&[PYLON, FORGE]),
        ROBOTICS_FACILITY | STARGATE | CITADEL => needs(&[PYLON, CYBERNETICS_CORE]),
        TEMPLAR_ARCHIVES => needs(&[PYLON, CITADEL]),
        OBSERVATORY | ROBOTICS_SUPPORT_BAY => needs(&[PYLON, ROBOTICS_FACILITY]),
        FLEET_BEACON => needs(&[PYLON, STARGATE]),
        ARBITER_TRIBUNAL => needs(&[PYLON, TEMPLAR_ARCHIVES, STARGATE]),
        // Town halls, supply, refineries, Creep Colony, Infested Terran: nothing.
        _ => needs(&[]),
    }
}

fn tech_requires(id: u8) -> &'static [u16] {
    match id {
        0 | 24 | 30 => &[ACADEMY],
        1 | 10 => &[COVERT_OPS],
        2 | 7 => &[SCIENCE_FACILITY],
        3 | 5 => &[MACHINE_SHOP],
        8 => &[PHYSICS_LAB],
        9 => &[CONTROL_TOWER],
        11 => &[HATCHERY],
        13 | 17 => &[QUEENS_NEST],
        15 | 16 => &[DEFILER_MOUND],
        LURKER_ASPECT => &[HYDRALISK_DEN, LAIR],
        19 | 20 | 27 | 31 => &[TEMPLAR_ARCHIVES],
        21 | 22 => &[ARBITER_TRIBUNAL],
        25 => &[FLEET_BEACON],
        _ => &[],
    }
}

fn upgrade_requires(id: u8, level: u8) -> &'static [u16] {
    let high = level >= 2;
    let top = level >= 3;
    match id {
        // Terran: levels 2 and 3 need a Science Facility.
        0 | 7 if high => &[ENGINEERING_BAY, SCIENCE_FACILITY],
        0 | 7 => &[ENGINEERING_BAY],
        1 | 2 | 8 | 9 if high => &[ARMORY, SCIENCE_FACILITY],
        1 | 2 | 8 | 9 => &[ARMORY],
        16 | 51 => &[ACADEMY],
        17 => &[MACHINE_SHOP],
        54 => &[MACHINE_SHOP, ARMORY],
        19 => &[SCIENCE_FACILITY],
        20 | 21 => &[COVERT_OPS],
        22 => &[CONTROL_TOWER],
        23 => &[PHYSICS_LAB],
        // Zerg: level 2 needs a Lair, level 3 a Hive.
        3 | 10 | 11 if top => &[EVOLUTION_CHAMBER, HIVE],
        3 | 10 | 11 if high => &[EVOLUTION_CHAMBER, LAIR],
        3 | 10 | 11 => &[EVOLUTION_CHAMBER],
        4 | 12 if top => &[SPIRE, HIVE],
        4 | 12 => &[SPIRE],
        24..=26 => &[LAIR],
        27 => &[SPAWNING_POOL],
        28 => &[SPAWNING_POOL, HIVE],
        29 | 30 => &[HYDRALISK_DEN],
        31 => &[QUEENS_NEST],
        32 => &[DEFILER_MOUND],
        52 | 53 => &[ULTRALISK_CAVERN],
        // Protoss.
        5 | 13 if high => &[FORGE, TEMPLAR_ARCHIVES],
        5 | 13 => &[FORGE],
        6 | 14 if high => &[CYBERNETICS_CORE, FLEET_BEACON],
        6 | 14 => &[CYBERNETICS_CORE],
        15 if high => &[FORGE, CYBERNETICS_CORE],
        15 => &[FORGE],
        33 => &[CYBERNETICS_CORE],
        34 => &[CITADEL],
        35..=37 => &[ROBOTICS_SUPPORT_BAY],
        38 | 39 => &[OBSERVATORY],
        40 | 49 => &[TEMPLAR_ARCHIVES],
        41..=43 | 47 => &[FLEET_BEACON],
        44 => &[ARBITER_TRIBUNAL],
        _ => &[],
    }
}

/// Tells whether a finished `have` meets a requirement for `need`: a Lair or a
/// Hive still counts as a Hatchery, a Greater Spire as a Spire.
pub fn counts_as(have: u16, need: u16) -> bool {
    have == need
        || match need {
            HATCHERY => matches!(have, LAIR | HIVE),
            LAIR => have == HIVE,
            SPIRE => have == GREATER_SPIRE,
            _ => false,
        }
}

/// What the race has at the start of a game: its town hall (and the Zerg
/// Overlord, which needs nothing).
fn start_buildings(race: Race) -> &'static [u16] {
    match race {
        Race::Terran => &[CC],
        Race::Zerg => &[HATCHERY],
        Race::Protoss => &[NEXUS],
        Race::Other(_) => &[],
    }
}

/// Why an order breaks the tech tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// A unit or building that is not finished yet at the order's moment.
    Unit(u16),
    /// A tech that is not researched yet.
    Tech(u8),
    /// Nothing left to morph from or merge (that many are needed).
    Source(u16, u8),
    /// No building free for the add-on.
    Parent(u16),
    /// The previous level of the upgrade is not finished.
    Level(u8),
}

/// An order of a build order that breaks the tech tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Problem {
    /// Index of the event.
    pub event: usize,
    pub missing: Missing,
}

/// Something the player has at some time: from `from` (finished) until
/// `until` (used up or lost; `u32::MAX` = for good).
#[derive(Clone, Copy)]
struct Have {
    id: u16,
    from: u32,
    until: u32,
    /// Already taken by a morph (it still counts as what it was until the
    /// morph finishes, but cannot be morphed again).
    used: bool,
}

/// Checks a build order against the tech tree. Orders that did not go
/// through (cancelled, rejected, supply blocked, impossible) are neither
/// checked nor counted; a lost building counts until it was gone. Events
/// must be in time order.
pub fn check(race: Race, events: &[Event]) -> Vec<Problem> {
    let mut have: Vec<Have> = start_buildings(race).iter().map(|&id| Have { id, from: 0, until: u32::MAX, used: false }).collect();
    let mut techs: Vec<(u8, u32)> = Vec::new();
    let mut upgrades: Vec<(u8, u8, u32)> = Vec::new();
    // Add-ons placed: (parent kind, until it was lost).
    let mut addons: Vec<(u16, u32)> = Vec::new();
    let mut problems = Vec::new();
    for (i, e) in events.iter().enumerate() {
        if !matches!(e.status, Status::Ok | Status::Lost) {
            continue;
        }
        let at = e.frame;
        let alive = |h: &Have, need: u16| counts_as(h.id, need) && h.from <= at && at < h.until;
        let r = rule(e.item, e.level);
        let mut missing = None;
        for &need in r.requires {
            if !have.iter().any(|h| alive(h, need)) {
                missing = Some(Missing::Unit(need));
                break;
            }
        }
        if missing.is_none()
            && let Some(t) = r.tech
            && !techs.iter().any(|&(id, done)| id == t && done <= at)
        {
            missing = Some(Missing::Tech(t));
        }
        if missing.is_none()
            && let Item::Upgrade(id) = e.item
            && e.level > 1
            && !upgrades.iter().any(|&(u, l, done)| u == id && l == e.level - 1 && done <= at)
        {
            missing = Some(Missing::Level(e.level - 1));
        }
        if missing.is_none()
            && let Some(parent) = r.addon_of
        {
            let parents = have.iter().filter(|h| alive(h, parent)).count();
            let taken = addons.iter().filter(|&&(p, until)| p == parent && at < until).count();
            if taken >= parents {
                missing = Some(Missing::Parent(parent));
            } else {
                addons.push((parent, if e.status == Status::Lost { e.end_frame.unwrap_or(u32::MAX) } else { u32::MAX }));
            }
        }
        if missing.is_none()
            && let Some((src, count)) = r.from
        {
            // The morph uses up its sources, the oldest ones first; they
            // keep counting as what they were until the morph finishes.
            let mut found: Vec<usize> =
                (0..have.len()).filter(|&k| have[k].id == src && !have[k].used && have[k].from <= at && at < have[k].until).collect();
            if found.len() < count as usize {
                missing = Some(Missing::Source(src, count));
            } else if !r.merge {
                found.sort_by_key(|&k| have[k].from);
                for &k in &found[..count as usize] {
                    have[k].used = true;
                    have[k].until = have[k].until.min(e.done_frame.max(at + 1));
                }
            }
        }
        if let Some(m) = missing {
            problems.push(Problem { event: i, missing: m });
        }
        // Even an order that breaks the rules gives what it makes, so one
        // mistake is reported once and not again for everything after it.
        let until = if e.status == Status::Lost { e.end_frame.unwrap_or(u32::MAX) } else { u32::MAX };
        match e.item {
            Item::Unit(id) | Item::Building(id) => have.push(Have { id, from: e.done_frame, until, used: false }),
            Item::Tech(id) => techs.push((id, e.done_frame)),
            Item::Upgrade(id) => upgrades.push((id, e.level.max(1), e.done_frame)),
            Item::Scout => {}
        }
    }
    problems
}

/// What holds an order back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// A unit or building that must be finished.
    Needs(u16),
    /// A tech that must be researched.
    Researched(u8),
    /// The previous level of the upgrade.
    Level(u8),
    /// No building of this kind finished and free (each makes one thing at
    /// a time; the next order starts the frame after the previous ends).
    Busy(u16),
    /// No larva at any Hatchery, Lair or Hive.
    Larva,
}

/// The earliest frame an order can start, and what decides it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bound {
    /// First legal frame.
    pub at: u32,
    /// The event that decides it (`None`: something the player starts with).
    pub by: Option<usize>,
    pub why: Why,
}

impl Bound {
    /// Frames the order starts too early (0 when it follows the rules).
    pub fn early(&self, frame: u32) -> u32 {
        self.at.saturating_sub(frame)
    }
}

/// A building that makes things one at a time.
struct Lane {
    kind: u16,
    ready: u32,
    free: u32,
    last: Option<usize>,
    built_by: Option<usize>,
}

/// A Hatchery and its larvae.
struct Nest {
    ready: u32,
    larva: u32,
    since: u32,
}

impl Nest {
    /// Larvae at `frame`, and from when the next one grows.
    fn grow(&mut self, frame: u32) {
        let max = crate::build_order::MAX_LARVA;
        let every = crate::build_order::LARVA_FRAMES;
        if frame < self.ready {
            return;
        }
        if self.larva < max {
            let start = self.since.max(self.ready);
            let born = frame.saturating_sub(start) / every;
            self.larva = (self.larva + born).min(max);
            self.since = if self.larva == max { frame } else { start + born * every };
        }
    }

    /// First frame from `frame` on with a larva here.
    fn next(&self, frame: u32) -> u32 {
        if frame < self.ready {
            return self.ready;
        }
        if self.larva > 0 { frame } else { self.since.max(self.ready) + crate::build_order::LARVA_FRAMES }
    }
}

/// For each event, the earliest frame the game's rules let it start and
/// what decides it: its requirements finished, a building of the kind that
/// makes it finished and free (any of them: the first one free), a larva.
/// The rules come from what the events before it (in time) do; events that
/// did not go through give `None`, and so does an event nothing holds back.
pub fn bounds(race: Race, events: &[Event]) -> Vec<Option<Bound>> {
    let ok = |e: &Event| matches!(e.status, Status::Ok | Status::Lost);
    let mut order: Vec<usize> = (0..events.len()).filter(|&i| ok(&events[i])).collect();
    order.sort_by_key(|&i| events[i].frame);
    let mut lanes: Vec<Lane> =
        start_buildings(race).iter().map(|&kind| Lane { kind, ready: 0, free: 0, last: None, built_by: None }).collect();
    let mut nests: Vec<(Nest, Option<usize>)> = Vec::new();
    if race == Race::Zerg {
        nests.push((Nest { ready: 0, larva: crate::build_order::MAX_LARVA, since: 0 }, None));
    }
    let mut done: Vec<usize> = Vec::new();
    let mut out = vec![None; events.len()];
    for i in order {
        let e = &events[i];
        let at = e.frame;
        let r = rule(e.item, e.level);
        let mut best: Option<Bound> = None;
        let mut keep = |b: Bound| {
            if best.is_none_or(|x| b.at > x.at) {
                best = Some(b);
            }
        };
        // Requirements: the first one of each kind that finishes.
        for &need in r.requires {
            if start_buildings(race).contains(&need) {
                continue;
            }
            let first = done
                .iter()
                .filter(|&&j| matches!(events[j].item, Item::Unit(id) | Item::Building(id) if counts_as(id, need)))
                .min_by_key(|&&j| events[j].done_frame);
            if let Some(&j) = first {
                keep(Bound { at: events[j].done_frame, by: Some(j), why: Why::Needs(need) });
            }
        }
        if let Some(t) = r.tech
            && let Some(&j) = done.iter().filter(|&&j| events[j].item == Item::Tech(t)).min_by_key(|&&j| events[j].done_frame)
        {
            keep(Bound { at: events[j].done_frame, by: Some(j), why: Why::Researched(t) });
        }
        if let Item::Upgrade(id) = e.item
            && e.level > 1
            && let Some(&j) = done
                .iter()
                .filter(|&&j| events[j].item == Item::Upgrade(id) && events[j].level == e.level - 1)
                .min_by_key(|&&j| events[j].done_frame)
        {
            keep(Bound { at: events[j].done_frame, by: Some(j), why: Why::Level(e.level - 1) });
        }
        // The building that makes it: the one that is free first.
        if let Some(p) = producer(race, e.item, e.level) {
            let start = |l: &Lane| l.ready.max(l.free);
            // A building free at the order's moment, else the first to be.
            let pick = (0..lanes.len())
                .filter(|&k| counts_as(lanes[k].kind, p))
                .min_by_key(|&k| (start(&lanes[k]) > at, start(&lanes[k])));
            if let Some(k) = pick {
                let l = &lanes[k];
                if l.free > l.ready {
                    keep(Bound { at: l.free, by: l.last, why: Why::Busy(p) });
                } else if l.built_by.is_some() {
                    keep(Bound { at: l.ready, by: l.built_by, why: Why::Needs(p) });
                }
                let l = &mut lanes[k];
                l.free = e.done_frame + crate::data::NEXT_IN_QUEUE_FRAMES;
                l.last = Some(i);
            }
        }
        // Zerg units hatch from a larva: the Hatchery with the most, or the
        // first to grow one.
        if race == Race::Zerg && matches!(e.item, Item::Unit(_)) && r.from.is_none() {
            for (n, _) in nests.iter_mut() {
                n.grow(at);
            }
            let k = (0..nests.len()).min_by_key(|&k| (nests[k].0.next(at), std::cmp::Reverse(nests[k].0.larva)));
            if let Some(k) = k {
                let when = nests[k].0.next(at);
                if when > at {
                    let by = nests[k].1;
                    keep(Bound { at: when, by, why: Why::Larva });
                }
                let n = &mut nests[k].0;
                n.grow(at.max(when));
                if n.larva == crate::build_order::MAX_LARVA {
                    n.since = at.max(when);
                }
                if n.larva > 0 {
                    n.larva -= 1;
                } else {
                    n.since = at.max(when);
                }
            }
        }
        out[i] = best;
        done.push(i);
        if let Item::Building(id) = e.item {
            lanes.push(Lane { kind: id, ready: e.done_frame, free: e.done_frame, last: None, built_by: Some(i) });
            if id == HATCHERY {
                nests.push((Nest { ready: e.done_frame, larva: 1, since: e.done_frame }, Some(i)));
            }
        }
    }
    out
}

/// The building that trains a unit or researches a tech or upgrade (Zerg
/// units come from larvae: none).
pub fn producer(race: Race, item: Item, level: u8) -> Option<u16> {
    if race == Race::Zerg && matches!(item, Item::Unit(_)) {
        return None;
    }
    match item {
        Item::Unit(_) | Item::Tech(_) | Item::Upgrade(_) => rule(item, level).requires.first().copied(),
        _ => None,
    }
}

/// The first frame what is missing is there: the earliest finish of an
/// order that gives it (`None` when nothing gives it).
pub fn ready_at(events: &[Event], missing: Missing) -> Option<u32> {
    let ok = |e: &&Event| matches!(e.status, Status::Ok | Status::Lost);
    match missing {
        Missing::Unit(need) => events
            .iter()
            .filter(ok)
            .filter(|e| matches!(e.item, Item::Unit(id) | Item::Building(id) if counts_as(id, need)))
            .map(|e| e.done_frame)
            .min(),
        Missing::Tech(t) => events.iter().filter(ok).filter(|e| e.item == Item::Tech(t)).map(|e| e.done_frame).min(),
        _ => None,
    }
}

/// Whether an item can be ordered at a moment, given the orders before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    /// It can be ordered then.
    Ready,
    /// What it needs is already ordered but not finished: it can be ordered
    /// from frame `at` on.
    Wait { missing: Missing, at: u32 },
    /// What it needs is not ordered at all.
    Locked(Missing),
}

/// Tells whether `item` (taking `time` frames) can be ordered at frame `at`,
/// after the orders of `events` given up to then (later ones do not count).
pub fn availability(race: Race, events: &[Event], item: Item, level: u8, time: u32, at: u32) -> Availability {
    let before: Vec<Event> = events.iter().filter(|e| e.frame <= at).cloned().collect();
    let missing_at = |frame: u32| {
        let mut v = before.clone();
        let source = if matches!(item, Item::Tech(_) | Item::Upgrade(_)) {
            crate::build_order::Source::Research
        } else {
            crate::build_order::Source::Build
        };
        v.push(Event {
            frame,
            order_frame: frame,
            slot: 0,
            done_frame: frame + time,
            item,
            source,
            level,
            supply_x2: 0,
            supply_cap_x2: 0,
            status: Status::Ok,
            end_frame: None,
            note: String::new(),
        });
        let last = v.len() - 1;
        check(race, &v).into_iter().find(|p| p.event == last).map(|p| p.missing)
    };
    let Some(missing) = missing_at(at) else { return Availability::Ready };
    let mut later: Vec<u32> = before.iter().map(|e| e.done_frame).filter(|&d| d > at).collect();
    later.sort_unstable();
    later.dedup();
    match later.into_iter().find(|&f| missing_at(f).is_none()) {
        Some(f) => Availability::Wait { missing, at: f },
        None => Availability::Locked(missing),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build_order::Source;

    fn ev(frame: u32, done: u32, item: Item) -> Event {
        Event {
            frame,
            order_frame: frame,
            slot: 0,
            done_frame: done,
            item,
            source: Source::Build,
            level: 0,
            supply_x2: 0,
            supply_cap_x2: 0,
            status: Status::Ok,
            end_frame: None,
            note: String::new(),
        }
    }

    #[test]
    fn the_rules_follow_the_games_own_flags() {
        use crate::game_types::{FLAG_REQUIRES_PSI, FLAG_TWO_PER_EGG, FLAG_WORKER};
        for d in crate::data::UNITS {
            let s = crate::data::stats(d.id).unwrap();
            // Every Protoss building that needs power needs a finished Pylon.
            if s.has(FLAG_REQUIRES_PSI) {
                assert!(unit_rule(d.id).requires.contains(&PYLON), "{} needs a Pylon", d.name);
            }
            if s.has(FLAG_WORKER) {
                assert_eq!(crate::data::worker(d.race), d.id, "{} is the worker", d.name);
            }
            assert_eq!(s.has(FLAG_TWO_PER_EGG), matches!(d.id, 37 | 47), "{} pairs", d.name);
            // Costs, times and supply: the game's own values.
            assert_eq!((d.minerals as u32, d.gas as u32, d.time as u32), (s.minerals, s.gas, s.time), "{}", d.name);
        }
        for d in crate::data::UPGRADES {
            let g = &crate::game_tables::UPGRADES[d.id as usize];
            assert_eq!(d.max_level(), g.max_level.max(1), "{}", d.name);
        }
    }

    #[test]
    fn a_building_makes_one_thing_at_a_time() {
        let probe = Item::Unit(64);
        let late = |v: &[Event]| -> Vec<(usize, Bound)> {
            bounds(Race::Protoss, v).into_iter().enumerate().filter_map(|(i, b)| b.filter(|b| b.at > v[i].frame).map(|b| (i, b))).collect()
        };
        // The second Probe starts before the first is done and a frame passed.
        let steps = [ev(0, 301, probe), ev(301, 602, probe), ev(603, 904, probe)];
        assert_eq!(late(&steps), vec![(1, Bound { at: 302, by: Some(0), why: Why::Busy(NEXUS) })]);
        // A Dragoon while the only Gateway still trains a Zealot.
        let steps = [
            ev(0, 100, Item::Building(PYLON)),
            ev(100, 1000, Item::Building(GATEWAY)),
            ev(1000, 1601, Item::Unit(65)),
            ev(1500, 2252, Item::Unit(66)),
        ];
        assert_eq!(late(&steps), vec![(3, Bound { at: 1602, by: Some(2), why: Why::Busy(GATEWAY) })]);
        // A second Gateway, finished: no wait.
        let mut two = steps.to_vec();
        two.insert(2, ev(100, 1000, Item::Building(GATEWAY)));
        assert!(late(&two).is_empty());
        // A second Nexus not finished yet does not help: the first is busy.
        let steps = [ev(0, 301, probe), ev(100, 2000, Item::Building(NEXUS)), ev(200, 501, probe)];
        assert_eq!(late(&steps), vec![(2, Bound { at: 302, by: Some(0), why: Why::Busy(NEXUS) })]);
        // A Zealot before its Gateway is done.
        let steps = [ev(0, 100, Item::Building(PYLON)), ev(100, 1000, Item::Building(GATEWAY)), ev(900, 1500, Item::Unit(65))];
        assert_eq!(late(&steps), vec![(2, Bound { at: 1000, by: Some(1), why: Why::Needs(GATEWAY) })]);
    }

    #[test]
    fn availability_tells_waiting_from_locked() {
        let steps = [ev(100, 500, Item::Building(PYLON)), ev(600, 1900, Item::Building(GATEWAY))];
        let zealot = Item::Unit(65);
        assert_eq!(availability(Race::Protoss, &steps, zealot, 0, 600, 2000), Availability::Ready);
        assert_eq!(
            availability(Race::Protoss, &steps, zealot, 0, 600, 700),
            Availability::Wait { missing: Missing::Unit(GATEWAY), at: 1900 }
        );
        assert_eq!(
            availability(Race::Protoss, &steps, Item::Building(STARGATE), 0, 1000, 2000),
            Availability::Locked(Missing::Unit(CYBERNETICS_CORE))
        );
        // Orders after the moment do not count.
        assert_eq!(availability(Race::Protoss, &steps, zealot, 0, 600, 300), Availability::Locked(Missing::Unit(GATEWAY)));
    }

    #[test]
    fn a_gateway_needs_a_finished_pylon() {
        let early = [ev(100, 500, Item::Building(PYLON)), ev(200, 1500, Item::Building(GATEWAY))];
        assert_eq!(check(Race::Protoss, &early), vec![Problem { event: 1, missing: Missing::Unit(PYLON) }]);
        let fine = [ev(100, 500, Item::Building(PYLON)), ev(600, 1900, Item::Building(GATEWAY))];
        assert!(check(Race::Protoss, &fine).is_empty());
    }

    #[test]
    fn the_core_needs_a_gateway_and_the_citadel_a_core() {
        let steps =
            [ev(100, 500, Item::Building(PYLON)), ev(600, 900, Item::Building(CYBERNETICS_CORE)), ev(700, 1000, Item::Building(CITADEL))];
        let p = check(Race::Protoss, &steps);
        assert_eq!(p[0], Problem { event: 1, missing: Missing::Unit(GATEWAY) });
        // The Core counts once placed, even if it broke a rule: the Citadel
        // then only misses that it is not finished.
        assert_eq!(p[1], Problem { event: 2, missing: Missing::Unit(CYBERNETICS_CORE) });
    }

    #[test]
    fn a_lost_building_stops_counting() {
        let mut pylon = ev(100, 500, Item::Building(PYLON));
        pylon.status = Status::Lost;
        pylon.end_frame = Some(800);
        let steps = [pylon, ev(600, 1900, Item::Building(GATEWAY)), ev(900, 2200, Item::Building(GATEWAY))];
        assert_eq!(check(Race::Protoss, &steps), vec![Problem { event: 2, missing: Missing::Unit(PYLON) }]);
    }

    #[test]
    fn morphs_use_up_what_they_come_from() {
        let steps = [ev(0, 10, Item::Building(SPAWNING_POOL)), ev(20, 30, Item::Building(LAIR)), ev(40, 50, Item::Building(LAIR))];
        assert_eq!(check(Race::Zerg, &steps), vec![Problem { event: 2, missing: Missing::Source(HATCHERY, 1) }]);
    }

    #[test]
    fn a_lair_still_counts_as_a_hatchery() {
        let steps = [
            ev(0, 10, Item::Building(SPAWNING_POOL)),
            ev(20, 30, Item::Building(LAIR)),
            ev(40, 50, Item::Unit(37)),
            ev(60, 70, Item::Building(SPIRE)),
        ];
        assert!(check(Race::Zerg, &steps).is_empty());
    }

    #[test]
    fn upgrade_levels_go_in_order() {
        let mut two = ev(100, 200, Item::Upgrade(13));
        two.level = 2;
        let steps = [ev(0, 10, Item::Building(PYLON)), ev(20, 30, Item::Building(FORGE)), two];
        assert_eq!(check(Race::Protoss, &steps), vec![Problem { event: 2, missing: Missing::Unit(TEMPLAR_ARCHIVES) }]);
    }

    #[test]
    fn add_ons_need_a_free_building() {
        let steps = [
            ev(0, 10, Item::Building(BARRACKS)),
            ev(20, 30, Item::Building(FACTORY)),
            ev(40, 50, Item::Building(MACHINE_SHOP)),
            ev(60, 70, Item::Building(MACHINE_SHOP)),
        ];
        assert_eq!(check(Race::Terran, &steps), vec![Problem { event: 3, missing: Missing::Parent(FACTORY) }]);
    }
}
