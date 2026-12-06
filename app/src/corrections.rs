//! Correction suggestions for a line of a build order, from the replays that
//! follow it: times, missing and rare
//! steps, changes of order and ways of leaving the line that repeat.

use std::collections::HashMap;
use std::path::Path;

use crate::bo::{self, BoFile, Step};
use crate::database::Database;
use crate::identify::{self, Order};

/// A time this far (15 seconds) from the replays' median is worth a look.
const TIME_GAP: u32 = 357;
/// Share of replays that makes a step common, and one that makes it rare.
const COMMON: f64 = 0.6;
const RARE: f64 = 0.4;
/// Share of replays that must leave the line the same way for a variation.
const BRANCH: f64 = 0.25;

/// What a suggestion proposes.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// Step (from 1) whose time and supply differ from the replays' median.
    Time { step: usize, frame: u32, median: u32, supply_x2: u16 },
    /// An order most replays have and the line lacks: its nth time (from 1).
    Add { item: String, nth: usize, median: u32 },
    /// A step few replays have.
    Rare { step: usize },
    /// Two steps the replays mostly do the other way round.
    Swap { first: usize, second: usize },
    /// Replays that leave the line at a step with the same order: a variation.
    /// `steps` are the first of those replays' orders from there on.
    Branch { step: usize, item: String, steps: Vec<Step> },
}

/// One suggestion and its evidence: the replays that back it, of `total`.
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub kind: Kind,
    pub replays: Vec<String>,
    pub total: usize,
}

/// A replay, its orders inside the window and the alignment with the line.
type Aligned<'a> = (&'a Played, Vec<Order>, Vec<Option<usize>>);

/// One replay that follows the line: a label and the player's orders.
pub struct Played {
    pub label: String,
    pub orders: Vec<Order>,
}

fn median(mut v: Vec<u32>) -> u32 {
    v.sort_unstable();
    v[v.len() / 2]
}

fn name(o: &Order) -> String {
    bo::item_name(o.item, o.level)
}

/// The suggestions for a line (its steps) from the replays that follow it.
pub fn suggest(steps: &[Step], played: &[Played]) -> Vec<Suggestion> {
    let total = played.len();
    if total == 0 {
        return Vec::new();
    }
    // The compared orders of the line, and the step (from 1) each one is.
    let kept: Vec<usize> = (0..steps.len()).filter(|&i| !identify::orders(&steps[i..=i], u32::MAX).is_empty()).collect();
    let line = identify::orders(steps, u32::MAX);
    let until = line.last().map_or(identify::WINDOW, |o| o.frame + 714);
    let aligned: Vec<Aligned> = played
        .iter()
        .map(|p| {
            let mine: Vec<Order> = p.orders.iter().copied().filter(|o| o.frame <= until).collect();
            let a = identify::align(&line, &mine);
            (p, mine, a)
        })
        .collect();
    let share = |n: usize| n as f64 / total as f64;
    let mut out = Vec::new();

    // Each step of the line is found by its occurrence, as the alignment keeps the order
    // and a swap would hide one of the two steps: the nth Gateway
    // of the line against the nth Gateway of the replay.
    let nth: Vec<usize> = (0..line.len()).map(|k| line[..=k].iter().filter(|o| name(o) == name(&line[k])).count()).collect();
    let at = |mine: &[Order], k: usize| mine.iter().filter(|o| name(o) == name(&line[k])).nth(nth[k] - 1).map(|o| o.frame);
    // Times and rare steps.
    for (k, o) in line.iter().enumerate() {
        let hits: Vec<(&str, Order)> = aligned
            .iter()
            .filter_map(|(p, mine, _)| mine.iter().filter(|x| name(x) == name(o)).nth(nth[k] - 1).map(|h| (p.label.as_str(), *h)))
            .collect();
        let step = kept[k] + 1;
        if share(hits.len()) < RARE {
            let missing = aligned.iter().filter(|(_, mine, _)| at(mine, k).is_none()).map(|(p, ..)| p.label.clone()).collect();
            out.push(Suggestion { kind: Kind::Rare { step }, replays: missing, total });
            continue;
        }
        if share(hits.len()) >= 0.5 {
            let m = median(hits.iter().map(|(_, h)| h.frame).collect());
            if m.abs_diff(o.frame) > TIME_GAP {
                let supply = median(hits.iter().map(|(_, h)| u32::from(h.supply_x2)).collect()) as u16;
                let replays = hits.iter().map(|(l, _)| (*l).to_owned()).collect();
                out.push(Suggestion { kind: Kind::Time { step, frame: o.frame, median: m, supply_x2: supply }, replays, total });
            }
        }
    }

    // Orders the line lacks: an item done more times than the line does it.
    let mut extra: HashMap<(String, usize), Vec<(String, u32)>> = HashMap::new();
    for (p, mine, _) in &aligned {
        let mut seen: HashMap<String, usize> = HashMap::new();
        for o in mine {
            let n = seen.entry(name(o)).or_default();
            *n += 1;
            if line.iter().filter(|x| name(x) == name(o)).count() < *n {
                extra.entry((name(o), *n)).or_default().push((p.label.clone(), o.frame));
            }
        }
    }
    let mut adds: Vec<_> = extra.into_iter().filter(|(_, v)| share(v.len()) >= COMMON).collect();
    adds.sort_by_key(|(_, v)| median(v.iter().map(|x| x.1).collect()));
    for ((item, nth), v) in adds {
        let m = median(v.iter().map(|x| x.1).collect());
        out.push(Suggestion { kind: Kind::Add { item, nth, median: m }, replays: v.into_iter().map(|x| x.0).collect(), total });
    }

    // Changes of order between neighbouring steps.
    for k in 1..line.len() {
        if name(&line[k - 1]) == name(&line[k]) {
            continue;
        }
        let swapped: Vec<String> = aligned
            .iter()
            .filter(|(_, mine, _)| matches!((at(mine, k - 1), at(mine, k)), (Some(x), Some(y)) if y < x))
            .map(|(p, ..)| p.label.clone())
            .collect();
        if share(swapped.len()) >= COMMON {
            out.push(Suggestion { kind: Kind::Swap { first: kept[k - 1] + 1, second: kept[k] + 1 }, replays: swapped, total });
        }
    }

    // Where each replay leaves the line: the first line step it lacks, and
    // what it does instead.
    let mut leaves: HashMap<(usize, String), (Vec<String>, Vec<Step>)> = HashMap::new();
    for (p, mine, a) in &aligned {
        let Some(k) = a.iter().position(Option::is_none) else { continue };
        let after = a[..k].iter().flatten().last().map_or(0, |j| j + 1);
        let Some(o) = mine.get(after) else { continue };
        let entry = leaves.entry((kept[k] + 1, name(o))).or_default();
        if entry.1.is_empty() {
            entry.1 = mine[after..].iter().map(|o| Step::new(o.frame, o.item, o.level)).collect();
        }
        entry.0.push(p.label.clone());
    }
    let mut branches: Vec<_> = leaves.into_iter().filter(|(_, v)| v.0.len() >= 3 && share(v.0.len()) >= BRANCH).collect();
    branches.sort_by(|a, b| b.1.0.len().cmp(&a.1.0.len()).then(a.0.cmp(&b.0)));
    for ((step, item), (replays, steps)) in branches {
        out.push(Suggestion { kind: Kind::Branch { step, item, steps }, replays, total });
    }
    out
}

/// A suggestion in one line of text, in the interface language.
pub fn describe(s: &Suggestion, steps: &[Step]) -> String {
    let t = crate::strings::tr();
    let fill = crate::i18n::fill;
    let item = |step: usize| steps.get(step - 1).map_or(String::new(), |st| bo::item_name(st.item, st.level));
    let what = match &s.kind {
        Kind::Time { step, frame, median, supply_x2 } => {
            fill(t.sug_time, &[step, &item(*step), &bo::clock(*frame), &bo::clock(*median), &(supply_x2 / 2)])
        }
        Kind::Add { item, nth, median } => fill(t.sug_add, &[item, nth, &bo::clock(*median)]),
        Kind::Rare { step } => fill(t.sug_rare, &[step, &item(*step)]),
        Kind::Swap { first, second } => fill(t.sug_swap, &[first, &item(*first), second, &item(*second)]),
        Kind::Branch { step, item: other, .. } => fill(t.sug_branch, &[step, &item(*step), other]),
    };
    format!("{what} [{}]", fill(t.sug_evidence, &[&s.replays.len(), &s.total]))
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
            Kind::Add { item, median, .. } => {
                if let Some((item, level)) = bo::item_from_name(item) {
                    added.push(Step::new(*median, item, level));
                }
            }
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

/// The replays of `folder` that follow `build` (its `line`, "" for the main
/// line) with at least `min`, and the suggestions they give.
pub fn for_line(folder: &Path, db: &Database, build: &str, line: &str, min: f64) -> Result<(Vec<Step>, Vec<Suggestion>), String> {
    let entry = db.get(build).ok_or_else(|| format!("{build}: not in the database"))?;
    if !line.is_empty() && entry.bo.variation(line).is_none() {
        return Err(format!("{build}: no variation {line}"));
    }
    let steps = entry.bo.line((!line.is_empty()).then_some(line));
    let rows = identify::identify(folder, db, Some(build), min);
    let mut played = Vec::new();
    for r in rows.iter().filter(|r| r.found.iter().any(|m| m.line == line)) {
        let Ok(bytes) = std::fs::read(&r.path) else { continue };
        let Ok(rep) = rep_core::parse(&bytes) else { continue };
        let own = BoFile::from_replay(&rep, r.index, "");
        played.push(Played { label: format!("{} ({})", r.replay, r.player), orders: identify::orders(&own.steps, identify::WINDOW) });
    }
    let found = suggest(&steps, &played);
    Ok((steps, found))
}

/// `--suggest <folder> --db <root> --build <id> [--line <id>] [--min-score 0.7]`.
pub fn cli(args: &[String]) -> i32 {
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    let (Some(folder), Some(root), Some(build)) = (args.first(), opt("--db"), opt("--build")) else {
        eprintln!("usage: --suggest <folder> --db <root> --build <id> [--line <id>] [--min-score 0.7]");
        return 2;
    };
    let min = opt("--min-score").and_then(|v| v.parse().ok()).unwrap_or(0.7);
    let line = opt("--line").map_or("", String::as_str);
    let db = match Database::load(Path::new(root)) {
        Ok(db) => db,
        Err(e) => {
            eprintln!("{root}: {e:?}");
            return 1;
        }
    };
    match for_line(Path::new(folder), &db, build, line, min) {
        Ok((steps, found)) => {
            if found.is_empty() {
                println!("No suggestions (no replay follows the line, or it already matches them).");
            }
            for s in &found {
                println!("{}", describe(s, &steps));
                for r in &s.replays {
                    println!("    {r}");
                }
            }
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rep_core::build_order::Item;

    fn step(item: Item, frame: u32) -> Step {
        Step::new(frame, item, 0)
    }

    fn o(item: Item, frame: u32) -> Order {
        Order { item, level: 0, frame, supply_x2: 20 }
    }

    #[test]
    fn suggestions() {
        let (pylon, gate, core, nexus) = (Item::Building(156), Item::Building(160), Item::Building(164), Item::Building(154));
        let steps = [step(pylon, 900), step(gate, 1500), step(nexus, 2000), step(core, 2600)];
        // Every replay: the Nexus a minute later, after the Core, and a Forge.
        let played: Vec<Played> = (0..5)
            .map(|i| Played {
                label: format!("r{i}"),
                orders: vec![o(pylon, 900), o(gate, 1500), o(core, 2500), o(nexus, 3300), o(Item::Building(166), 3000)],
            })
            .collect();
        let s = suggest(&steps, &played);
        assert!(s.iter().any(|s| matches!(s.kind, Kind::Time { step: 3, .. }) && s.replays.len() == 5));
        assert!(s.iter().any(|s| s.kind == Kind::Swap { first: 3, second: 4 }));
        assert!(s.iter().any(|s| matches!(&s.kind, Kind::Add { item, nth: 1, .. } if item == "Forge")));
        assert!(!s.iter().any(|s| matches!(s.kind, Kind::Rare { .. })));
    }

    #[test]
    fn applying() {
        let (pylon, gate, forge) = (Item::Building(156), Item::Building(160), Item::Building(166));
        let mut steps = vec![step(pylon, 900), step(gate, 1500), step(forge, 1600)];
        let ok = |kind| Suggestion { kind, replays: Vec::new(), total: 1 };
        apply(
            &mut steps,
            &[
                ok(Kind::Time { step: 2, frame: 1500, median: 2000, supply_x2: 20 }),
                ok(Kind::Rare { step: 3 }),
                ok(Kind::Add { item: "Pylon".into(), nth: 2, median: 1800 }),
            ],
        );
        let got: Vec<(Item, u32)> = steps.iter().map(|s| (s.item, s.frame)).collect();
        assert_eq!(got, [(pylon, 900), (pylon, 1800), (gate, 2000)]);
    }
}
