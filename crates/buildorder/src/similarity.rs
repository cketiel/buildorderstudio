//! How much a replay's orders look like a line of a build order.
//!
//! The orders of the first minutes are aligned with the line: an edit
//! distance over the items in order, where a missing key step (tech, an
//! expansion) costs more than a moved supply building, and a step done late
//! or early costs part of its weight.

use replay::build_order::{Item, Status};
use replay::data;
use replay::header::Race;
use replay::ids::UnitType;

use crate::bo::{BoFile, Step};

/// The part of the game compared: the first six minutes.
pub const WINDOW: u32 = 8571;
/// A time difference of this many frames (one minute) costs a whole step.
const FULL_SHIFT: f64 = 1428.0;
/// Orders counted after the last step of a line: half a minute.
pub const AFTER_LAST: u32 = 714;
/// Lines this close to the best one are reported with it.
pub const MARGIN: f64 = 0.05;
/// Costs closer than this are the same: the rest is rounding.
const SAME_COST: f64 = 1e-9;

/// One compared order: item and moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Order {
    /// What was ordered.
    pub item: Item,
    /// Its upgrade level (0 for everything else).
    pub level: u8,
    /// When.
    pub frame: u32,
    /// Supply used before the order, in half units.
    pub supply_x2: u16,
}

/// How much a step weighs: workers are left out (build orders do not always
/// write them), supply is cheap, tech and expansions are dear.
pub fn weight(o: &Order) -> f64 {
    match o.item {
        Item::Tech(_) | Item::Upgrade(_) => 3.0,
        Item::Scout => 0.5,
        Item::Building(id) | Item::Unit(id) => match data::unit(id) {
            _ if matches!(id, UnitType::NEXUS | UnitType::COMMAND_CENTER | UnitType::HATCHERY) => 3.0,
            Some(d) if d.provides_x2 > 0 => 1.0,
            Some(d) if d.kind == data::Kind::Building => 2.0,
            _ => 1.0,
        },
    }
}

fn is_worker(item: Item) -> bool {
    matches!(item, Item::Unit(id) if [Race::Protoss, Race::Terran, Race::Zerg].iter().any(|&r| data::worker(r) == id))
}

/// The orders of a list of steps inside the window, without workers.
pub fn orders(steps: &[Step], until: u32) -> Vec<Order> {
    steps
        .iter()
        .filter(|s| s.frame <= until && s.status == Status::Ok && !is_worker(s.item))
        .map(|s| Order { item: s.item, level: s.level, frame: s.frame, supply_x2: s.supply_x2 })
        .collect()
}

/// Similarity of a replay's orders with a line, from 0 to 1.
pub fn score(line: &[Order], played: &[Order]) -> f64 {
    let total: f64 = line.iter().chain(played).map(weight).sum();
    if total == 0.0 {
        return 0.0;
    }
    let last = costs(line, played).last().and_then(|row| row.last()).copied().unwrap_or(total);
    1.0 - last / total
}

/// Cost of taking one order for the other: how far apart in time they are, if
/// they are the same item.
fn pair_cost(a: &Order, b: &Order) -> Option<f64> {
    let shift = (f64::from(a.frame) - f64::from(b.frame)).abs() / FULL_SHIFT;
    (a.item == b.item && a.level == b.level).then(|| weight(a) * shift.min(1.0))
}

/// The table of the edit distance: `[i][j]` is the cost of the first `i` steps
/// of the line against the first `j` orders played.
fn costs(line: &[Order], played: &[Order]) -> Vec<Vec<f64>> {
    let mut table = vec![vec![0.0f64; played.len() + 1]; line.len() + 1];
    for j in 1..=played.len() {
        table[0][j] = table[0][j - 1] + weight(&played[j - 1]);
    }
    for i in 1..=line.len() {
        table[i][0] = table[i - 1][0] + weight(&line[i - 1]);
        for j in 1..=played.len() {
            let mut best = (table[i - 1][j] + weight(&line[i - 1])).min(table[i][j - 1] + weight(&played[j - 1]));
            if let Some(cost) = pair_cost(&line[i - 1], &played[j - 1]) {
                best = best.min(table[i - 1][j - 1] + cost);
            }
            table[i][j] = best;
        }
    }
    table
}

/// Which played order each step of the line was matched with, by the same
/// alignment as [`score`].
pub fn align(line: &[Order], played: &[Order]) -> Vec<Option<usize>> {
    let table = costs(line, played);
    let mut out = vec![None; line.len()];
    let (mut i, mut j) = (line.len(), played.len());
    while i > 0 && j > 0 {
        if let Some(cost) = pair_cost(&line[i - 1], &played[j - 1])
            && (table[i][j] - (table[i - 1][j - 1] + cost)).abs() < SAME_COST
        {
            out[i - 1] = Some(j - 1);
            i -= 1;
            j -= 1;
        } else if (table[i][j] - (table[i - 1][j] + weight(&line[i - 1]))).abs() < SAME_COST {
            i -= 1;
        } else {
            j -= 1;
        }
    }
    out
}

/// One identified line.
#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    /// Id of the build order.
    pub build: String,
    /// Variation id, empty for the main line.
    pub line: String,
    /// How much it looks like the line, from 0 to 1.
    pub score: f64,
}

/// Every line of a build order: (variation id or "", steps).
fn lines(f: &BoFile) -> Vec<(String, Vec<Step>)> {
    std::iter::once((String::new(), f.steps.clone())).chain(f.variations.iter().map(|v| (v.id.clone(), f.line(Some(&v.id))))).collect()
}

/// Scores of every line of one build order for a player. `opponent` is the
/// other player's orders in a 1v1, compared with each variation's
/// opponent steps when it has them.
pub fn score_build(f: &BoFile, played: &[Step], opponent: Option<&[Step]>) -> Vec<(String, f64)> {
    lines(f)
        .into_iter()
        .map(|(id, steps)| {
            let line = orders(&steps, WINDOW);
            let until = line.last().map_or(WINDOW, |o| (o.frame + AFTER_LAST).min(WINDOW));
            let mut s = score(&line, &orders(played, until));
            let seen = f.variation(&id).map(|v| v.opponent_steps.as_slice()).unwrap_or_default();
            if let (false, Some(opp)) = (seen.is_empty(), opponent) {
                let seen = orders(seen, WINDOW);
                let until = seen.last().map_or(WINDOW, |o| (o.frame + AFTER_LAST).min(WINDOW));
                s = 0.8 * s + 0.2 * score(&seen, &orders(opp, until));
            }
            (id, s)
        })
        .collect()
}

/// The lines within [`MARGIN`] of the best, best first, at least `min`.
pub fn best(all: Vec<Match>, min: f64) -> Vec<Match> {
    let top = all.iter().map(|m| m.score).fold(0.0, f64::max);
    let mut out: Vec<Match> = all.into_iter().filter(|m| m.score >= min && m.score >= top - MARGIN).collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| a.build.cmp(&b.build)).then_with(|| a.line.cmp(&b.line)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn o(item: Item, frame: u32) -> Order {
        Order { item, level: 0, frame, supply_x2: 0 }
    }

    #[test]
    fn scores() {
        let pylon = Item::Building(UnitType::PYLON);
        let gate = Item::Building(UnitType::GATEWAY);
        let nexus = Item::Building(UnitType::NEXUS);
        let line = [o(pylon, 900), o(gate, 1500), o(nexus, 2600)];
        assert!((score(&line, &line) - 1.0).abs() < 1e-9);
        // Late by half a minute: a little less.
        let late = [o(pylon, 900), o(gate, 1500), o(nexus, 3314)];
        assert!(score(&line, &late) > 0.8 && score(&line, &late) < 1.0);
        // Missing the expansion costs more than missing the pylon.
        assert!(score(&line, &line[..2]) < score(&line, &line[1..]));
        assert_eq!(score(&[], &[]), 0.0);
    }

    #[test]
    fn margin() {
        let m = |b: &str, s| Match { build: b.into(), line: String::new(), score: s };
        let got = best(vec![m("a", 0.9), m("b", 0.87), m("c", 0.6), m("d", 0.95)], 0.7);
        assert_eq!(got.iter().map(|m| m.build.as_str()).collect::<Vec<_>>(), ["d", "a"]);
    }
}
