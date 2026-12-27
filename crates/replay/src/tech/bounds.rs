//! The earliest moment each order of a build order can start.

use crate::build_order::{Event, Item, LARVA_FRAMES, MAX_LARVA, Status};
use crate::data::NEXT_IN_QUEUE_FRAMES;
use crate::header::Race;
use crate::ids::{TechType, UnitType};

use super::{counts_as, producer, rule, start_buildings};

/// What holds an order back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// A unit or building that must be finished.
    Needs(UnitType),
    /// A tech that must be researched.
    Researched(TechType),
    /// The previous level of the upgrade.
    Level(u8),
    /// No building of this kind finished and free (each makes one thing at
    /// a time; the next order starts the frame after the previous ends).
    Busy(UnitType),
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
    /// What holds the order back.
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
    kind: UnitType,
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
        let max = MAX_LARVA;
        let every = LARVA_FRAMES;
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
        if self.larva > 0 { frame } else { self.since.max(self.ready) + LARVA_FRAMES }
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
        nests.push((Nest { ready: 0, larva: MAX_LARVA, since: 0 }, None));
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
            let pick = (0..lanes.len()).filter(|&k| counts_as(lanes[k].kind, p)).min_by_key(|&k| (start(&lanes[k]) > at, start(&lanes[k])));
            if let Some(k) = pick {
                let l = &lanes[k];
                if l.free > l.ready {
                    keep(Bound { at: l.free, by: l.last, why: Why::Busy(p) });
                } else if l.built_by.is_some() {
                    keep(Bound { at: l.ready, by: l.built_by, why: Why::Needs(p) });
                }
                let l = &mut lanes[k];
                l.free = e.done_frame + NEXT_IN_QUEUE_FRAMES;
                l.last = Some(i);
            }
        }
        // Zerg units hatch from a larva: the Hatchery with the most, or the
        // first to grow one.
        if race == Race::Zerg && matches!(e.item, Item::Unit(_)) && r.from.is_none() {
            for (n, _) in &mut nests {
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
                if n.larva == MAX_LARVA {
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
            if id == UnitType::HATCHERY {
                nests.push((Nest { ready: e.done_frame, larva: 1, since: e.done_frame }, Some(i)));
            }
        }
    }
    out
}
