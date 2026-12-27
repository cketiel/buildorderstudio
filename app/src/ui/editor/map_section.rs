//! The map section of a replay's panel: what the measured times tell of the game.
//!
//! One part a player: where it starts, the fastest order to look for the enemy, how its first scout did
//! and how long an enemy scout takes to reach its main. For a 1v1, the attack times between the two.

use maps::{Game, KnownMap, Outcome, Relation, Route, Side, Travel};
use replay::build_order::BuildOrder;
use replay::data;
use replay::header::Race;

use crate::i18n::fill;
use crate::strings as s;
use crate::ui::view::PlayerLabel;
use buildorder::bo;

use super::{MapLine, MapLineKind};

/// Two bases whose times differ by less than this many frames (a second) cannot be told apart by them.
const ALIKE_FRAMES: u32 = 24;

/// Between the items of a list.
const SEPARATOR: &str = " · ";

/// A player of the replay on the map.
struct Player<'g> {
    name: String,
    side: &'g Side,
    base: u8,
}

/// The lines of the section: `None` for the game means the map is not in the table.
pub(crate) fn lines(game: Option<&Game<'_>>, bo: &BuildOrder) -> Vec<MapLine> {
    let t = s::tr();
    let mut out = vec![MapLine::heading(t.map_heading)];
    let Some(game) = game else {
        out.push(MapLine::text(t.map_unknown));
        return out;
    };
    let map = game.map();
    out.push(MapLine::new(map_title(map), MapLineKind::Title));
    let players: Vec<Player<'_>> = (0..bo.players.len())
        .filter_map(|i| {
            let side = game.side(bo.players[i].player.slot_index)?;
            Some(Player { name: PlayerLabel::of(bo, i).name, side, base: side.base? })
        })
        .collect();
    for p in &players {
        out.push(MapLine::text(fill(t.map_start, &[&p.name, &clock(game, p.base)])));
    }
    if let [a, b] = players.as_slice()
        && let Some(relation) = game.relation(a.base, b.base)
    {
        out.push(MapLine::text(relation_text(relation)));
    }
    // The enemy is known only in a 1v1.
    let enemy = |k: usize| if players.len() == 2 { players.get(1 - k) } else { None };
    for (k, p) in players.iter().enumerate() {
        scouting(&mut out, game, p, enemy(k));
    }
    for (k, p) in players.iter().enumerate() {
        defence(&mut out, game, p, enemy(k).map(|e| e.side.race));
    }
    if let [a, b] = players.as_slice() {
        attack(&mut out, game, a, b);
    }
    out
}

/// A map's name, with the one players know it by.
pub(super) fn map_title(map: &KnownMap) -> String {
    if map.aka.is_empty() { map.title.clone() } else { format!("{} ({})", map.title, map.aka) }
}

/// How two start locations lie, in words.
pub(super) fn relation_text(relation: Relation) -> &'static str {
    let t = s::tr();
    match relation {
        Relation::Horizontal => t.map_horizontal,
        Relation::Vertical => t.map_vertical,
        Relation::Diagonal => t.map_diagonal,
    }
}

/// How a player can find the enemy, and how its scout did.
fn scouting(out: &mut Vec<MapLine>, game: &Game<'_>, p: &Player<'_>, enemy: Option<&Player<'_>>) {
    let t = s::tr();
    let worker = data::worker(p.side.race);
    out.push(MapLine::new(fill(t.map_scouting, &[&p.name]), MapLineKind::Subheading));
    let others = game.map().bases.iter().filter(|b| b.number != p.base);
    let sees: Vec<String> = others
        .map(|b| format!("{} → {}", b.clock, time_or_why(game.travel(Route::MainToMain, p.base, b.number, worker), Travel::seen)))
        .collect();
    out.push(MapLine::text(fill(t.map_sees, &[&sees.join(SEPARATOR)])));
    if let Some(search) = game.search(p.base, worker)
        && search.sightings.len() > 1
    {
        let order: Vec<String> = search.sightings.iter().map(|s| clock(game, s.base)).collect();
        out.push(MapLine::text(fill(t.map_order, &[&order.join(" → "), &bo::clock(search.average)])));
    }
    let Some(review) = enemy.and_then(|e| game.review(p.side, e.base)) else { return };
    let enemy = enemy.map_or(0, |e| e.base);
    // The path up to the enemy's main: what came after is no longer scouting.
    let upto = review.visits.iter().position(|&v| v == enemy).map_or(review.visits.len(), |at| at + 1);
    let path: Vec<String> = review.visits[..upto].iter().map(|&v| clock(game, v)).collect();
    let left = bo::clock(review.left);
    out.push(MapLine::text(if path.is_empty() {
        fill(t.map_scout_nowhere, &[&left])
    } else {
        fill(t.map_scout_left, &[&left, &path.join(", ")])
    }));
    let line = match (review.seen, review.straight) {
        (Some(seen), Some(straight)) if seen <= straight => fill(t.map_scout_straight, &[&bo::clock(seen)]),
        (Some(seen), Some(straight)) => {
            fill(t.map_scout_detour, &[&bo::clock(seen), &bo::clock(straight), &format!("+{}", bo::clock(seen - straight))])
        }
        (None, Some(straight)) => fill(t.map_scout_missed, &[&bo::clock(straight)]),
        _ => return,
    };
    out.push(MapLine::text(line));
}

/// How long an enemy worker takes to reach a player's main from each other base.
fn defence(out: &mut Vec<MapLine>, game: &Game<'_>, p: &Player<'_>, enemy: Option<Race>) {
    let t = s::tr();
    let worker = data::worker(enemy.unwrap_or(p.side.race));
    out.push(MapLine::new(fill(t.map_defence, &[&p.name]), MapLineKind::Subheading));
    let trips: Vec<(u8, Option<&Travel>)> = game
        .map()
        .bases
        .iter()
        .filter(|b| b.number != p.base)
        .map(|b| (b.clock, game.travel(Route::MainToMain, b.number, p.base, worker)))
        .collect();
    let list: Vec<String> = trips.iter().map(|&(c, trip)| format!("{c} → {}", time_or_why(trip, Travel::arrived))).collect();
    out.push(MapLine::text(fill(t.map_arrives, &[&list.join(SEPARATOR)])));
    let times: Vec<(u8, u32)> = trips.iter().filter_map(|&(c, trip)| Some((c, trip?.arrived()?))).collect();
    for (k, &(a, ta)) in times.iter().enumerate() {
        for &(b, tb) in &times[k + 1..] {
            if ta.abs_diff(tb) < ALIKE_FRAMES {
                out.push(MapLine::new(fill(t.map_alike, &[&clock_name(a), &clock_name(b)]), MapLineKind::Caveat));
            }
        }
    }
}

/// The time each unit of the two races takes from one player's natural and main to the other's. Workers
/// are left out: their trips are the scouting's.
fn attack(out: &mut Vec<MapLine>, game: &Game<'_>, from: &Player<'_>, to: &Player<'_>) {
    let t = s::tr();
    let races = [from.side.race, to.side.race];
    let workers = races.map(data::worker);
    out.push(MapLine::new(fill(t.map_attack, &[&from.name, &to.name]), MapLineKind::Subheading));
    for (route, label) in [(Route::NaturalToNatural, t.map_nat_nat), (Route::MainToMain, t.map_main_main)] {
        let list: Vec<String> = game
            .travels(route, from.base, to.base)
            .filter_map(|trip| {
                let unit = data::unit(trip.unit)?;
                (races.contains(&unit.race) && !workers.contains(&trip.unit))
                    .then(|| format!("{} {}", unit.name, time_or_why(Some(trip), Travel::arrived)))
            })
            .collect();
        if !list.is_empty() {
            out.push(MapLine::text(fill(label, &[&list.join(SEPARATOR)])));
        }
    }
}

/// A time as m:ss, or why there is none.
fn time_or_why(trip: Option<&Travel>, frames: impl Fn(&Travel) -> Option<u32>) -> String {
    let t = s::tr();
    match trip {
        Some(trip) => match (frames(trip), trip.outcome) {
            (Some(f), _) => bo::clock(f),
            (None, Outcome::Unreached) => t.map_unreached.to_owned(),
            (None, _) => t.map_no_time.to_owned(),
        },
        None => t.map_no_time.to_owned(),
    }
}

/// A base by its clock position, as players name it ("5 o'clock").
pub(super) fn clock(game: &Game<'_>, base: u8) -> String {
    game.base(base).map_or_else(String::new, |b| clock_name(b.clock))
}

fn clock_name(hour: u8) -> String {
    let t = s::tr();
    if hour == 1 { t.map_clock_one.to_owned() } else { fill(t.map_clock, &[&hour]) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(lines: &[MapLine]) -> Vec<&str> {
        lines.iter().map(|l| l.text.as_str()).collect()
    }

    /// A replay of the test corpus; `None` when the corpus is not installed (see docs/CORPUS.md).
    fn corpus(name: &str) -> Option<Vec<u8>> {
        std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/corpus").join(name)).ok()
    }

    #[test]
    fn a_map_without_times_says_so() {
        let Some(data) = corpus("scr121_1v1_pvz_polypoid.rep") else { return };
        let lines = lines(None, &replay::parse(&data).unwrap());
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].kind, MapLineKind::Heading);
        assert_eq!(lines[1].text, s::tr().map_unknown);
    }

    #[test]
    fn a_replay_on_a_known_map_gets_every_part() {
        let Some(data) = corpus("scr121_1v1_zvt_long_knockout.rep") else {
            eprintln!("no replays in tests/corpus; skipped (see docs/CORPUS.md)");
            return;
        };
        let bo = replay::parse(&data).unwrap();
        let game = Game::from_replay(&data, maps::Table::builtin()).unwrap();
        let lines = lines(game.as_ref(), &bo);
        let t = s::tr();
        assert_eq!(lines[1].text, "KnockOut 1.4");
        let subheadings = lines.iter().filter(|l| l.kind == MapLineKind::Subheading).count();
        // Scouting and scouts in the main for each player, and the attack.
        assert_eq!(subheadings, 5, "{:#?}", texts(&lines));
        assert!(texts(&lines).contains(&t.map_diagonal), "11 and 5 o'clock lie across the map");
        // Workers are not in the attack times; the Zergling is.
        let attack = lines.iter().rev().find(|l| l.kind == MapLineKind::Text).unwrap();
        assert!(attack.text.contains("Zergling") && !attack.text.contains("SCV") && !attack.text.contains("Drone"), "{}", attack.text);
    }
}
