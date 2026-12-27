//! The tech tree: what each unit, building, tech and upgrade needs, and a
//! check of a build order against it.
//!
//! The rules follow Brood War as BWAPI describes it (`UnitType::whatBuilds`,
//! `requiredUnits`, `TechType::whatResearches`, `UpgradeType::whatsRequired`),
//! written here as data. A requirement must be finished at the moment of the
//! order; a building that was lost stops counting once it is gone.

use crate::build_order::{Event, Item, Status};
use crate::header::Race;
use crate::ids::{TechType, UnitType, UpgradeType};

mod availability;
mod bounds;
mod rules;

pub use availability::{Availability, availability};
pub use bounds::{Bound, Why, bounds};
pub use rules::{Rule, counts_as, producer, rule};

/// What the race has at the start of a game: its town hall (and the Zerg
/// Overlord, which needs nothing).
pub(crate) fn start_buildings(race: Race) -> &'static [UnitType] {
    match race {
        Race::Terran => &[UnitType::COMMAND_CENTER],
        Race::Zerg => &[UnitType::HATCHERY],
        Race::Protoss => &[UnitType::NEXUS],
        Race::Other(_) => &[],
    }
}

/// Why an order breaks the tech tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// A unit or building that is not finished yet at the order's moment.
    Unit(UnitType),
    /// A tech that is not researched yet.
    Tech(TechType),
    /// Nothing left to morph from or merge (that many are needed).
    Source(UnitType, u8),
    /// No building free for the add-on.
    Parent(UnitType),
    /// The previous level of the upgrade is not finished.
    Level(u8),
}

/// An order of a build order that breaks the tech tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Problem {
    /// Index of the event.
    pub event: usize,
    /// What it needed and was not there.
    pub missing: Missing,
}

/// Something the player has at some time: from `from` (finished) until
/// `until` (used up or lost; `u32::MAX` = for good).
#[derive(Debug, Clone, Copy)]
struct Have {
    id: UnitType,
    from: u32,
    until: u32,
    /// Already taken by a morph (it still counts as what it was until the
    /// morph finishes, but cannot be morphed again).
    used: bool,
}

impl Have {
    fn is_there(&self, at: u32) -> bool {
        self.from <= at && at < self.until
    }
}

/// A tech, and when it is researched.
#[derive(Debug, Clone, Copy)]
struct Researched {
    id: TechType,
    done: u32,
}

/// A level of an upgrade, and when it is researched.
#[derive(Debug, Clone, Copy)]
struct Upgraded {
    id: UpgradeType,
    level: u8,
    done: u32,
}

/// The place an add-on takes next to a building.
#[derive(Debug, Clone, Copy)]
struct Attached {
    parent: UnitType,
    /// Until it was lost.
    until: u32,
}

/// What the player has as the orders go by.
#[derive(Debug)]
struct Holdings {
    units: Vec<Have>,
    techs: Vec<Researched>,
    upgrades: Vec<Upgraded>,
    addons: Vec<Attached>,
}

impl Holdings {
    fn new(race: Race) -> Self {
        let units = start_buildings(race).iter().map(|&id| Have { id, from: 0, until: u32::MAX, used: false }).collect();
        Holdings { units, techs: Vec::new(), upgrades: Vec::new(), addons: Vec::new() }
    }

    /// How many things that count as `need` are there at a frame.
    fn count(&self, need: UnitType, at: u32) -> usize {
        self.units.iter().filter(|h| counts_as(h.id, need) && h.is_there(at)).count()
    }

    /// Orders an event: what it needs and is not there, if anything. When nothing is missing, the order
    /// takes the place of an add-on or uses up what it morphs from.
    fn order(&mut self, event: &Event) -> Option<Missing> {
        let at = event.frame;
        let rule = rule(event.item, event.level);
        if let Some(&need) = rule.requires.iter().find(|&&need| self.count(need, at) == 0) {
            return Some(Missing::Unit(need));
        }
        if let Some(tech) = rule.tech
            && !self.techs.iter().any(|t| t.id == tech && t.done <= at)
        {
            return Some(Missing::Tech(tech));
        }
        if let Item::Upgrade(id) = event.item
            && event.level > 1
            && !self.upgrades.iter().any(|u| u.id == id && u.level == event.level - 1 && u.done <= at)
        {
            return Some(Missing::Level(event.level - 1));
        }
        if let Some(parent) = rule.addon_of {
            let taken = self.addons.iter().filter(|a| a.parent == parent && at < a.until).count();
            if taken >= self.count(parent, at) {
                return Some(Missing::Parent(parent));
            }
            self.addons.push(Attached { parent, until: gone_at(event) });
        }
        let (source, count) = rule.from?;
        self.morph(source, count, rule.merge, event)
    }

    /// Uses up what a morph starts from, the oldest ones first; they keep counting as what they were until
    /// the morph finishes.
    fn morph(&mut self, source: UnitType, count: u8, merge: bool, event: &Event) -> Option<Missing> {
        let at = event.frame;
        let mut found: Vec<&mut Have> = self.units.iter_mut().filter(|h| h.id == source && !h.used && h.is_there(at)).collect();
        if found.len() < usize::from(count) {
            return Some(Missing::Source(source, count));
        }
        if !merge {
            found.sort_by_key(|h| h.from);
            for have in found.into_iter().take(count.into()) {
                have.used = true;
                have.until = have.until.min(event.done_frame.max(at + 1));
            }
        }
        None
    }

    /// Adds what an event makes.
    fn add(&mut self, event: &Event) {
        let done = event.done_frame;
        match event.item {
            Item::Unit(id) | Item::Building(id) => self.units.push(Have { id, from: done, until: gone_at(event), used: false }),
            Item::Tech(id) => self.techs.push(Researched { id, done }),
            Item::Upgrade(id) => self.upgrades.push(Upgraded { id, level: event.level.max(1), done }),
            Item::Scout => {}
        }
    }
}

/// When what an event makes is lost (`u32::MAX`: never).
fn gone_at(event: &Event) -> u32 {
    if event.status == Status::Lost { event.end_frame.unwrap_or(u32::MAX) } else { u32::MAX }
}

/// Checks a build order against the tech tree. Orders that did not go
/// through (cancelled, rejected, supply blocked, impossible) are neither
/// checked nor counted; a lost building counts until it was gone. Events
/// must be in time order.
pub fn check(race: Race, events: &[Event]) -> Vec<Problem> {
    let mut holdings = Holdings::new(race);
    let mut problems = Vec::new();
    for (i, event) in events.iter().enumerate() {
        if !matches!(event.status, Status::Ok | Status::Lost) {
            continue;
        }
        if let Some(missing) = holdings.order(event) {
            problems.push(Problem { event: i, missing });
        }
        // Even an order that breaks the rules gives what it makes, so one
        // mistake is reported once and not again for everything after it.
        holdings.add(event);
    }
    problems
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build_order::Source;

    fn ev(frame: u32, done: u32, item: Item) -> Event {
        Event { done_frame: done, ..Event::new(frame, item, Source::Build) }
    }

    #[test]
    fn the_rules_follow_the_games_own_flags() {
        use crate::game_types::UnitFlags;
        for d in crate::data::UNITS {
            let s = crate::data::stats(d.id).unwrap();
            // Every Protoss building that needs power needs a finished Pylon.
            if s.flags.contains(UnitFlags::REQUIRES_PSI) {
                assert!(rules::unit_rule(d.id).requires.contains(&UnitType::PYLON), "{} needs a Pylon", d.name);
            }
            if s.flags.contains(UnitFlags::WORKER) {
                assert_eq!(crate::data::worker(d.race), d.id, "{} is the worker", d.name);
            }
            assert_eq!(
                s.flags.contains(UnitFlags::TWO_PER_EGG),
                matches!(d.id, UnitType::ZERGLING | UnitType::SCOURGE),
                "{} pairs",
                d.name
            );
            // Costs, times and supply: the game's own values.
            assert_eq!((u32::from(d.minerals), u32::from(d.gas), u32::from(d.time)), (s.minerals, s.gas, s.time), "{}", d.name);
        }
        for d in crate::data::UPGRADES {
            let g = &crate::game_tables::UPGRADES[d.id.index()];
            assert_eq!(d.max_level(), g.max_level.max(1), "{}", d.name);
        }
    }

    #[test]
    fn a_building_makes_one_thing_at_a_time() {
        let probe = Item::Unit(UnitType::PROBE);
        let late = |v: &[Event]| -> Vec<(usize, Bound)> {
            bounds(Race::Protoss, v).into_iter().enumerate().filter_map(|(i, b)| b.filter(|b| b.at > v[i].frame).map(|b| (i, b))).collect()
        };
        // The second Probe starts before the first is done and a frame passed.
        let steps = [ev(0, 301, probe), ev(301, 602, probe), ev(603, 904, probe)];
        assert_eq!(late(&steps), vec![(1, Bound { at: 302, by: Some(0), why: Why::Busy(UnitType::NEXUS) })]);
        // A Dragoon while the only Gateway still trains a Zealot.
        let steps = [
            ev(0, 100, Item::Building(UnitType::PYLON)),
            ev(100, 1000, Item::Building(UnitType::GATEWAY)),
            ev(1000, 1601, Item::Unit(UnitType::ZEALOT)),
            ev(1500, 2252, Item::Unit(UnitType::DRAGOON)),
        ];
        assert_eq!(late(&steps), vec![(3, Bound { at: 1602, by: Some(2), why: Why::Busy(UnitType::GATEWAY) })]);
        // A second Gateway, finished: no wait.
        let mut two = steps.to_vec();
        two.insert(2, ev(100, 1000, Item::Building(UnitType::GATEWAY)));
        assert_eq!(late(&two), []);
        // A second Nexus not finished yet does not help: the first is busy.
        let steps = [ev(0, 301, probe), ev(100, 2000, Item::Building(UnitType::NEXUS)), ev(200, 501, probe)];
        assert_eq!(late(&steps), vec![(2, Bound { at: 302, by: Some(0), why: Why::Busy(UnitType::NEXUS) })]);
        // A Zealot before its Gateway is done.
        let steps = [
            ev(0, 100, Item::Building(UnitType::PYLON)),
            ev(100, 1000, Item::Building(UnitType::GATEWAY)),
            ev(900, 1500, Item::Unit(UnitType::ZEALOT)),
        ];
        assert_eq!(late(&steps), vec![(2, Bound { at: 1000, by: Some(1), why: Why::Needs(UnitType::GATEWAY) })]);
    }

    #[test]
    fn availability_tells_waiting_from_locked() {
        let steps = [ev(100, 500, Item::Building(UnitType::PYLON)), ev(600, 1900, Item::Building(UnitType::GATEWAY))];
        let zealot = Item::Unit(UnitType::ZEALOT);
        assert_eq!(availability(Race::Protoss, &steps, zealot, 0, 600, 2000), Availability::Ready);
        assert_eq!(
            availability(Race::Protoss, &steps, zealot, 0, 600, 700),
            Availability::Wait { missing: Missing::Unit(UnitType::GATEWAY), at: 1900 }
        );
        assert_eq!(
            availability(Race::Protoss, &steps, Item::Building(UnitType::STARGATE), 0, 1000, 2000),
            Availability::Locked(Missing::Unit(UnitType::CYBERNETICS_CORE))
        );
        // Orders after the moment do not count.
        assert_eq!(availability(Race::Protoss, &steps, zealot, 0, 600, 300), Availability::Locked(Missing::Unit(UnitType::GATEWAY)));
    }

    #[test]
    fn a_gateway_needs_a_finished_pylon() {
        let early = [ev(100, 500, Item::Building(UnitType::PYLON)), ev(200, 1500, Item::Building(UnitType::GATEWAY))];
        assert_eq!(check(Race::Protoss, &early), vec![Problem { event: 1, missing: Missing::Unit(UnitType::PYLON) }]);
        let fine = [ev(100, 500, Item::Building(UnitType::PYLON)), ev(600, 1900, Item::Building(UnitType::GATEWAY))];
        assert_eq!(check(Race::Protoss, &fine), []);
    }

    #[test]
    fn the_core_needs_a_gateway_and_the_citadel_a_core() {
        let steps = [
            ev(100, 500, Item::Building(UnitType::PYLON)),
            ev(600, 900, Item::Building(UnitType::CYBERNETICS_CORE)),
            ev(700, 1000, Item::Building(UnitType::CITADEL_OF_ADUN)),
        ];
        let p = check(Race::Protoss, &steps);
        assert_eq!(p[0], Problem { event: 1, missing: Missing::Unit(UnitType::GATEWAY) });
        // The Core counts once placed, even if it broke a rule: the Citadel
        // then only misses that it is not finished.
        assert_eq!(p[1], Problem { event: 2, missing: Missing::Unit(UnitType::CYBERNETICS_CORE) });
    }

    #[test]
    fn a_lost_building_stops_counting() {
        let mut pylon = ev(100, 500, Item::Building(UnitType::PYLON));
        pylon.status = Status::Lost;
        pylon.end_frame = Some(800);
        let steps = [pylon, ev(600, 1900, Item::Building(UnitType::GATEWAY)), ev(900, 2200, Item::Building(UnitType::GATEWAY))];
        assert_eq!(check(Race::Protoss, &steps), vec![Problem { event: 2, missing: Missing::Unit(UnitType::PYLON) }]);
    }

    #[test]
    fn morphs_use_up_what_they_come_from() {
        let steps = [
            ev(0, 10, Item::Building(UnitType::SPAWNING_POOL)),
            ev(20, 30, Item::Building(UnitType::LAIR)),
            ev(40, 50, Item::Building(UnitType::LAIR)),
        ];
        assert_eq!(check(Race::Zerg, &steps), vec![Problem { event: 2, missing: Missing::Source(UnitType::HATCHERY, 1) }]);
    }

    #[test]
    fn a_lair_still_counts_as_a_hatchery() {
        let steps = [
            ev(0, 10, Item::Building(UnitType::SPAWNING_POOL)),
            ev(20, 30, Item::Building(UnitType::LAIR)),
            ev(40, 50, Item::Unit(UnitType::ZERGLING)),
            ev(60, 70, Item::Building(UnitType::SPIRE)),
        ];
        assert_eq!(check(Race::Zerg, &steps), []);
    }

    #[test]
    fn upgrade_levels_go_in_order() {
        let mut two = ev(100, 200, Item::Upgrade(UpgradeType::PROTOSS_GROUND_WEAPONS));
        two.level = 2;
        let steps = [ev(0, 10, Item::Building(UnitType::PYLON)), ev(20, 30, Item::Building(UnitType::FORGE)), two];
        assert_eq!(check(Race::Protoss, &steps), vec![Problem { event: 2, missing: Missing::Unit(UnitType::TEMPLAR_ARCHIVES) }]);
    }

    #[test]
    fn add_ons_need_a_free_building() {
        let steps = [
            ev(0, 10, Item::Building(UnitType::BARRACKS)),
            ev(20, 30, Item::Building(UnitType::FACTORY)),
            ev(40, 50, Item::Building(UnitType::MACHINE_SHOP)),
            ev(60, 70, Item::Building(UnitType::MACHINE_SHOP)),
        ];
        assert_eq!(check(Race::Terran, &steps), vec![Problem { event: 3, missing: Missing::Parent(UnitType::FACTORY) }]);
    }
}
