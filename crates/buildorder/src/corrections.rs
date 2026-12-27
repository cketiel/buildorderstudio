//! Correction suggestions for a line of a build order, from the replays that
//! follow it: times, missing and rare steps, changes of order and ways of
//! leaving the line that repeat.

use std::collections::BTreeMap;

use replay::build_order::Item;

use crate::bo::{self, Step};
use crate::similarity::{AFTER_LAST, Order, WINDOW, align, orders};

/// A time this far (15 seconds) from the replays' median is worth a look.
const TIME_GAP: u32 = 357;
/// Share of replays that makes a step common.
const COMMON: f64 = 0.6;
/// Share of replays with a step needed to compare its time.
const ENOUGH: f64 = 0.5;
/// Share of replays that makes a step rare.
const RARE: f64 = 0.4;
/// Share of replays that must leave the line the same way for a variation.
const BRANCH: f64 = 0.25;
/// Replays that must do it, whatever their share.
const BRANCH_REPLAYS: usize = 3;

/// What a suggestion proposes. Steps are numbered from 1.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// A step whose time and supply differ from the replays' median.
    Time {
        /// The step.
        step: usize,
        /// Its frame in the line.
        frame: u32,
        /// The replays' median frame.
        median: u32,
        /// Supply used in the replays at that moment, in half units.
        supply_x2: u16,
    },
    /// An order most replays have and the line lacks.
    Add {
        /// What they order.
        item: Item,
        /// Its upgrade level (0 for everything else).
        level: u8,
        /// Which of the orders of that item it is (from 1).
        nth: usize,
        /// The replays' median frame.
        median: u32,
    },
    /// A step few replays have.
    Rare {
        /// The step.
        step: usize,
    },
    /// Two steps the replays mostly do the other way round.
    Swap {
        /// The step that comes first in the line.
        first: usize,
        /// The one after it.
        second: usize,
    },
    /// Replays that leave the line at a step with the same order: a variation.
    Branch {
        /// The step where they leave it.
        step: usize,
        /// What they order instead.
        item: Item,
        /// Its upgrade level (0 for everything else).
        level: u8,
        /// The orders of the first of those replays from there on.
        steps: Vec<Step>,
    },
}

/// One suggestion and its evidence.
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    /// What it proposes.
    pub kind: Kind,
    /// Labels of the replays that back it.
    pub replays: Vec<String>,
    /// How many replays were compared.
    pub total: usize,
}

/// One replay that follows the line.
#[derive(Clone, Debug)]
pub struct Played {
    /// What to call it.
    pub label: String,
    /// The player's orders.
    pub orders: Vec<Order>,
}

/// What an order asks for, to tell orders of the same thing apart from others.
type Ordered = (Item, u8);

fn ordered(o: &Order) -> Ordered {
    (o.item, o.level)
}

/// A replay next to the line.
struct Aligned<'a> {
    label: &'a str,
    /// Its orders up to a little after the end of the line.
    orders: Vec<Order>,
    /// The order each step of the line was matched with.
    matched: Vec<Option<usize>>,
}

/// The replays that backed something, with the moment in each.
#[derive(Default)]
struct Evidence {
    labels: Vec<String>,
    frames: Vec<u32>,
}

/// The middle value; 0 if there is none.
fn median<T: Ord + Copy + Default>(mut values: Vec<T>) -> T {
    values.sort_unstable();
    values.get(values.len() / 2).copied().unwrap_or_default()
}

/// The line and the replays compared with it.
struct Comparison<'a> {
    /// The orders of the line that are compared.
    line: Vec<Order>,
    /// The step (from 1) each of them is.
    step: Vec<usize>,
    /// Which of the orders of its item each one is (from 1).
    nth: Vec<usize>,
    replays: Vec<Aligned<'a>>,
}

impl<'a> Comparison<'a> {
    fn new(steps: &[Step], played: &'a [Played]) -> Self {
        let line = orders(steps, u32::MAX);
        let step = (0..steps.len()).filter(|&i| !orders(&steps[i..=i], u32::MAX).is_empty()).map(|i| i + 1).collect();
        let nth = (0..line.len()).map(|k| line[..=k].iter().filter(|o| ordered(o) == ordered(&line[k])).count()).collect();
        let until = line.last().map_or(WINDOW, |o| o.frame + AFTER_LAST);
        let replays = played
            .iter()
            .map(|p| {
                let orders: Vec<Order> = p.orders.iter().copied().filter(|o| o.frame <= until).collect();
                let matched = align(&line, &orders);
                Aligned { label: &p.label, orders, matched }
            })
            .collect();
        Comparison { line, step, nth, replays }
    }

    /// Share of the replays this many are.
    fn share(&self, replays: usize) -> f64 {
        #[expect(clippy::cast_precision_loss, reason = "counts of replays are far below 2^52")]
        let share = replays as f64 / self.replays.len() as f64;
        share
    }

    /// The order of a replay that is the line's `k`th. It is found by its
    /// occurrence (the nth Gateway of the line against the nth Gateway of the
    /// replay): the alignment keeps the order, so a swap would hide one of the
    /// two steps.
    fn same<'r>(&self, replay: &'r Aligned, k: usize) -> Option<&'r Order> {
        replay.orders.iter().filter(|o| ordered(o) == ordered(&self.line[k])).nth(self.nth[k] - 1)
    }

    fn suggestion(&self, kind: Kind, replays: Vec<String>) -> Suggestion {
        Suggestion { kind, replays, total: self.replays.len() }
    }

    /// Steps at another time, and steps few replays have.
    fn times_and_rare(&self, out: &mut Vec<Suggestion>) {
        for (k, order) in self.line.iter().enumerate() {
            let step = self.step[k];
            let (with, without): (Vec<_>, Vec<_>) = self.replays.iter().map(|r| (r.label, self.same(r, k))).partition(|(_, o)| o.is_some());
            let labels = |list: &[(&str, Option<&Order>)]| list.iter().map(|(label, _)| (*label).to_owned()).collect();
            if self.share(with.len()) < RARE {
                out.push(self.suggestion(Kind::Rare { step }, labels(&without)));
            } else if self.share(with.len()) >= ENOUGH {
                let found = || with.iter().filter_map(|(_, o)| *o);
                let middle = median(found().map(|o| o.frame).collect());
                if middle.abs_diff(order.frame) > TIME_GAP {
                    let supply_x2 = median(found().map(|o| o.supply_x2).collect());
                    out.push(self.suggestion(Kind::Time { step, frame: order.frame, median: middle, supply_x2 }, labels(&with)));
                }
            }
        }
    }

    /// Orders the line lacks: an item ordered more times than the line does.
    fn missing(&self, out: &mut Vec<Suggestion>) {
        let mut extra: BTreeMap<(Ordered, usize), Evidence> = BTreeMap::new();
        for replay in &self.replays {
            let mut seen: BTreeMap<Ordered, usize> = BTreeMap::new();
            for o in &replay.orders {
                let n = seen.entry(ordered(o)).or_default();
                *n += 1;
                if self.line.iter().filter(|x| ordered(x) == ordered(o)).count() < *n {
                    let evidence = extra.entry((ordered(o), *n)).or_default();
                    evidence.labels.push(replay.label.to_owned());
                    evidence.frames.push(o.frame);
                }
            }
        }
        let mut found: Vec<Suggestion> = Vec::new();
        for (((item, level), nth), evidence) in extra {
            if self.share(evidence.labels.len()) >= COMMON {
                found.push(self.suggestion(Kind::Add { item, level, nth, median: median(evidence.frames) }, evidence.labels));
            }
        }
        found.sort_by_key(|s| if let Kind::Add { median, .. } = s.kind { median } else { 0 });
        out.extend(found);
    }

    /// Neighbouring steps the replays do the other way round.
    fn swaps(&self, out: &mut Vec<Suggestion>) {
        for k in 1..self.line.len() {
            if ordered(&self.line[k - 1]) == ordered(&self.line[k]) {
                continue;
            }
            let swapped: Vec<String> = self
                .replays
                .iter()
                .filter(|r| matches!((self.same(r, k - 1), self.same(r, k)), (Some(x), Some(y)) if y.frame < x.frame))
                .map(|r| r.label.to_owned())
                .collect();
            if self.share(swapped.len()) >= COMMON {
                out.push(self.suggestion(Kind::Swap { first: self.step[k - 1], second: self.step[k] }, swapped));
            }
        }
    }

    /// Where the replays leave the line: the first step each one lacks, and
    /// what it orders instead.
    fn branches(&self, out: &mut Vec<Suggestion>) {
        let mut leaves: BTreeMap<(usize, Ordered), Suggestion> = BTreeMap::new();
        for replay in &self.replays {
            let Some(k) = replay.matched.iter().position(Option::is_none) else { continue };
            let after = replay.matched[..k].iter().flatten().last().map_or(0, |j| j + 1);
            let Some(o) = replay.orders.get(after) else { continue };
            let leave = leaves.entry((self.step[k], ordered(o))).or_insert_with(|| {
                let steps = replay.orders[after..].iter().map(|o| Step::new(o.frame, o.item, o.level)).collect();
                self.suggestion(Kind::Branch { step: self.step[k], item: o.item, level: o.level, steps }, Vec::new())
            });
            leave.replays.push(replay.label.to_owned());
        }
        let mut found: Vec<((usize, String), Suggestion)> = leaves
            .into_iter()
            .filter(|(_, s)| s.replays.len() >= BRANCH_REPLAYS && self.share(s.replays.len()) >= BRANCH)
            .map(|((step, (item, level)), s)| ((step, bo::item_name(item, level)), s))
            .collect();
        // Those with more replays first, then by step and name.
        found.sort_by(|a, b| b.1.replays.len().cmp(&a.1.replays.len()).then_with(|| a.0.cmp(&b.0)));
        out.extend(found.into_iter().map(|(_, s)| s));
    }
}

/// The suggestions for a line (its steps) from the replays that follow it.
pub fn suggest(steps: &[Step], played: &[Played]) -> Vec<Suggestion> {
    if played.is_empty() {
        return Vec::new();
    }
    let comparison = Comparison::new(steps, played);
    let mut out = Vec::new();
    comparison.times_and_rare(&mut out);
    comparison.missing(&mut out);
    comparison.swaps(&mut out);
    comparison.branches(&mut out);
    out
}

/// Applies accepted suggestions to a line's steps (the ones they were made
/// for): new times, swapped times, steps taken out and steps added, then
/// the steps are put back in time order. A new variation is not made here.
pub fn apply(steps: &mut Vec<Step>, accepted: &[Suggestion]) {
    let mut frames: Vec<u32> = steps.iter().map(|s| s.frame).collect();
    let mut drop = vec![false; steps.len()];
    let mut added = Vec::new();
    for s in accepted {
        match &s.kind {
            Kind::Time { step, median, .. } => frames[step - 1] = *median,
            Kind::Swap { first, second } => frames.swap(first - 1, second - 1),
            Kind::Rare { step } => drop[step - 1] = true,
            Kind::Add { item, level, median, .. } => added.push(Step::new(*median, *item, *level)),
            Kind::Branch { .. } => {}
        }
    }
    let mut out: Vec<Step> = steps
        .drain(..)
        .zip(frames)
        .zip(drop)
        .filter(|(_, d)| !d)
        .map(|((mut st, f), _)| {
            st.frame = f;
            st
        })
        .collect();
    out.extend(added);
    out.sort_by_key(|s| s.frame);
    *steps = out;
}

#[cfg(test)]
mod tests {
    use super::*;
    use replay::ids::UnitType;

    fn step(item: Item, frame: u32) -> Step {
        Step::new(frame, item, 0)
    }

    fn o(item: Item, frame: u32) -> Order {
        Order { item, level: 0, frame, supply_x2: 20 }
    }

    #[test]
    fn suggestions() {
        let (pylon, gate, core, nexus) = (
            Item::Building(UnitType::PYLON),
            Item::Building(UnitType::GATEWAY),
            Item::Building(UnitType::CYBERNETICS_CORE),
            Item::Building(UnitType::NEXUS),
        );
        let steps = [step(pylon, 900), step(gate, 1500), step(nexus, 2000), step(core, 2600)];
        // Every replay: the Nexus a minute later, after the Core, and a Forge.
        let played: Vec<Played> = (0..5)
            .map(|i| Played {
                label: format!("r{i}"),
                orders: vec![o(pylon, 900), o(gate, 1500), o(core, 2500), o(nexus, 3300), o(Item::Building(UnitType::FORGE), 3000)],
            })
            .collect();
        let s = suggest(&steps, &played);
        assert!(s.iter().any(|s| matches!(s.kind, Kind::Time { step: 3, .. }) && s.replays.len() == 5));
        assert!(s.iter().any(|s| s.kind == Kind::Swap { first: 3, second: 4 }));
        assert!(s.iter().any(|s| matches!(&s.kind, Kind::Add { item, nth: 1, .. } if *item == Item::Building(UnitType::FORGE))));
        assert!(!s.iter().any(|s| matches!(s.kind, Kind::Rare { .. })));
    }

    #[test]
    fn applying() {
        let (pylon, gate, forge) = (Item::Building(UnitType::PYLON), Item::Building(UnitType::GATEWAY), Item::Building(UnitType::FORGE));
        let mut steps = vec![step(pylon, 900), step(gate, 1500), step(forge, 1600)];
        let ok = |kind| Suggestion { kind, replays: Vec::new(), total: 1 };
        apply(
            &mut steps,
            &[
                ok(Kind::Time { step: 2, frame: 1500, median: 2000, supply_x2: 20 }),
                ok(Kind::Rare { step: 3 }),
                ok(Kind::Add { item: pylon, level: 0, nth: 2, median: 1800 }),
            ],
        );
        let got: Vec<(Item, u32)> = steps.iter().map(|s| (s.item, s.frame)).collect();
        assert_eq!(got, [(pylon, 900), (pylon, 1800), (gate, 2000)]);
    }
}
