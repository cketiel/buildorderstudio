//! A replay seen on its map: where each player started, how fast the enemy can be found, how well the
//! first scout did and how long an attack takes.
//!
//! Every time comes from the [`Table`]. A time made by adding trips up (a scout going from one base to the
//! next) is approximate: a scout that has seen a main walks on from short of it. Times are frames at
//! Fastest speed.

use crate::MapId;
use crate::table::{Base, KnownMap, Route, Table, Travel};
use replay::container::Sections;
use replay::header::{Header, Race};
use replay::ids::UnitType;
use replay::position::Position;
use replay::scout::Scouting;

/// A point belongs to a base when it is this close to its main or its natural, in pixels (20 tiles).
const NEAR_BASE: u32 = 20 * 32;

/// A replay on a map of the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game<'t> {
    table: &'t Table,
    map: &'t KnownMap,
    sides: Vec<Side>,
}

/// A player and what the replay tells of its start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Side {
    /// Slot of the player in the replay's header.
    pub slot_index: u8,
    /// Its race.
    pub race: Race,
    /// Number of the base it started at, when the replay shows it.
    pub base: Option<u8>,
    /// The scouts it sent, in order.
    pub scouts: Vec<Scout>,
}

/// A worker a player sent to look for the enemy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scout {
    /// Frame it was sent away.
    pub left: u32,
    /// Bases it was sent to, in order, without the player's own.
    pub visits: Vec<u8>,
}

/// How two start locations lie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    /// Side by side, at the same height.
    Horizontal,
    /// One above the other.
    Vertical,
    /// Across the map.
    Diagonal,
}

/// A base a scout looks at, and when.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sighting {
    /// Number of the base.
    pub base: u8,
    /// Frames from leaving until its main is seen.
    pub frames: u32,
}

/// The fastest order to look for the enemy from a base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Search {
    /// Every other base, in the order to look at them; after the first, the times are added up trip by trip.
    pub sightings: Vec<Sighting>,
    /// Frames from leaving until the enemy's base is known, on average, every base being as likely. The last
    /// base needs no look: when every other one is empty, the enemy is there. 0 when only one base is left.
    pub average: u32,
}

impl Search {
    /// What makes an order faster: the average time until the enemy is known, then the time to look at every
    /// base.
    fn rank(&self) -> (u32, u32) {
        (self.average, self.sightings.last().map_or(0, |s| s.frames))
    }
}

/// A scout of the replay against the straight trip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoutReview {
    /// Frame it was sent away.
    pub left: u32,
    /// Bases it was sent to, in order.
    pub visits: Vec<u8>,
    /// Frame it saw the enemy's main following its own path, trip by trip: approximate. `None` when it was
    /// never sent there or a trip has no time.
    pub seen: Option<u32>,
    /// Frame it would have seen it going straight there.
    pub straight: Option<u32>,
}

impl<'t> Game<'t> {
    /// Reads a replay and finds its map in the table; `Ok(None)` when the map is not there.
    ///
    /// # Errors
    ///
    /// A [`replay::Error`] when the replay cannot be read.
    pub fn from_replay(data: &[u8], table: &'t Table) -> Result<Option<Game<'t>>, replay::Error> {
        Game::from_sections(&replay::container::read_sections(data)?, table)
    }

    /// The same, from a replay already unpacked.
    ///
    /// # Errors
    ///
    /// A [`replay::Error`] when the header cannot be read.
    pub fn from_sections(sections: &Sections, table: &'t Table) -> Result<Option<Game<'t>>, replay::Error> {
        let Some(map) = table.map(MapId::of_chk(&sections.map)) else { return Ok(None) };
        let header = replay::header::parse_header(sections)?;
        let scouting = replay::build_order::scouting(&header, &sections.commands);
        Ok(Some(Game::new(table, map, &header, &scouting)))
    }

    /// A game from a replay's header and the scouting of its players, in the header's order.
    pub fn new(table: &'t Table, map: &'t KnownMap, header: &Header, scouting: &[Scouting]) -> Game<'t> {
        let sides = header
            .players
            .iter()
            .zip(scouting)
            .map(|(player, scouting)| {
                let base = scouting.base().and_then(|at| base_near(map, at));
                let sent = scouting.found.iter().zip(&scouting.trails);
                let scouts = sent.map(|(&left, trail)| Scout { left, visits: visits(map, base, trail.iter().map(|m| m.target)) }).collect();
                Side { slot_index: player.slot_index, race: player.race, base, scouts }
            })
            .collect();
        Game { table, map, sides }
    }

    /// A known map with no game on it, to look at its trips.
    pub fn on_map(table: &'t Table, map: &'t KnownMap) -> Game<'t> {
        Game { table, map, sides: Vec::new() }
    }

    /// The map.
    pub fn map(&self) -> &'t KnownMap {
        self.map
    }

    /// The players, in the order of the replay's header.
    pub fn sides(&self) -> &[Side] {
        &self.sides
    }

    /// The player in this slot of the header.
    pub fn side(&self, slot_index: u8) -> Option<&Side> {
        self.sides.iter().find(|s| s.slot_index == slot_index)
    }

    /// A base of the map by its number.
    pub fn base(&self, number: u8) -> Option<&'t Base> {
        self.map.bases.iter().find(|b| b.number == number)
    }

    /// How two bases lie: from the positions of their mains, one side at least twice the other.
    pub fn relation(&self, a: u8, b: u8) -> Option<Relation> {
        let (a, b) = (self.base(a)?.main, self.base(b)?.main);
        let (dx, dy) = (a.x.abs_diff(b.x), a.y.abs_diff(b.y));
        Some(if dy >= dx * 2 {
            Relation::Vertical
        } else if dx >= dy * 2 {
            Relation::Horizontal
        } else {
            Relation::Diagonal
        })
    }

    /// A trip of the map.
    pub fn travel(&self, route: Route, from: u8, to: u8, unit: UnitType) -> Option<&'t Travel> {
        self.table.travel(self.map.id, route, from, to, unit)
    }

    /// Frames for a unit to see a main from another, when measured.
    pub fn seen(&self, from: u8, to: u8, unit: UnitType) -> Option<u32> {
        self.travel(Route::MainToMain, from, to, unit)?.seen()
    }

    /// The way a worker goes from a main to another, when it was recorded.
    pub fn path(&self, from: u8, to: u8, unit: UnitType) -> Option<&'t [Position]> {
        self.table.path(self.map.id, from, to, unit).map(|p| p.points.as_slice())
    }

    /// The trips of every unit along a route, in the order of the table.
    pub fn travels(&self, route: Route, from: u8, to: u8) -> impl Iterator<Item = &'t Travel> + use<'t> {
        self.table.travels(self.map.id).filter(move |t| t.route == route && t.from == from && t.to == to)
    }

    /// The fastest order to look at every other base with this unit, by the average time until the enemy's
    /// base is known, then by the time to look at them all. `None` when a trip has no time.
    pub fn search(&self, from: u8, unit: UnitType) -> Option<Search> {
        let others: Vec<u8> = self.map.bases.iter().map(|b| b.number).filter(|&n| n != from).collect();
        let mut best: Option<Search> = None;
        for order in permutations(&others) {
            let Some(sightings) = self.sightings(from, &order, unit) else { continue };
            let search = Search { average: average_until_known(&sightings), sightings };
            if best.as_ref().is_none_or(|b| search.rank() < b.rank()) {
                best = Some(search);
            }
        }
        best
    }

    /// The first scout of the replay against the straight trip to the enemy's main.
    pub fn review(&self, side: &Side, enemy: u8) -> Option<ScoutReview> {
        let (from, scout) = (side.base?, side.scouts.first()?);
        let unit = replay::data::worker(side.race);
        let seen = scout
            .visits
            .iter()
            .position(|&v| v == enemy)
            .and_then(|at| self.sightings(from, &scout.visits[..=at], unit))
            .and_then(|s| s.last().map(|s| scout.left + s.frames));
        let straight = self.seen(from, enemy, unit).map(|f| scout.left + f);
        Some(ScoutReview { left: scout.left, visits: scout.visits.clone(), seen, straight })
    }

    /// The sightings of the bases in this order, from a base, trip by trip.
    fn sightings(&self, from: u8, order: &[u8], unit: UnitType) -> Option<Vec<Sighting>> {
        let mut at = from;
        let mut frames = 0;
        let mut out = Vec::with_capacity(order.len());
        for &base in order {
            frames += self.seen(at, base, unit)?;
            out.push(Sighting { base, frames });
            at = base;
        }
        Some(out)
    }
}

/// The base whose main or natural is nearest a point, if one is near.
fn base_near(map: &KnownMap, at: Position) -> Option<u8> {
    map.bases
        .iter()
        .map(|b| (b.number, at.distance_squared(b.main).min(at.distance_squared(b.natural))))
        .filter(|&(_, d)| d < u64::from(NEAR_BASE).pow(2))
        .min_by_key(|&(_, d)| d)
        .map(|(n, _)| n)
}

/// The bases a scout was sent to, in order: each once, the player's own left out.
fn visits(map: &KnownMap, own: Option<u8>, targets: impl Iterator<Item = Position>) -> Vec<u8> {
    let mut out = Vec::new();
    for base in targets.filter_map(|t| base_near(map, t)) {
        if Some(base) != own && !out.contains(&base) {
            out.push(base);
        }
    }
    out
}

/// Average frames until the enemy's base is known: each base is as likely, and the last is known when the
/// one before it is seen empty.
fn average_until_known(sightings: &[Sighting]) -> u32 {
    let count = sightings.len();
    if count < 2 {
        return 0;
    }
    let sum: u64 = (0..count).map(|i| u64::from(sightings[i.min(count - 2)].frames)).sum();
    u32::try_from(sum / count as u64).expect("an average of frames fits in a frame count")
}

/// Every order of a few items (at most 7 on a map of 8 bases: 5,040 orders).
fn permutations(items: &[u8]) -> Vec<Vec<u8>> {
    if items.len() <= 1 {
        return vec![items.to_vec()];
    }
    let mut out = Vec::new();
    for (i, &first) in items.iter().enumerate() {
        let mut rest = items.to_vec();
        rest.remove(i);
        for mut tail in permutations(&rest) {
            tail.insert(0, first);
            out.push(tail);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(title: &str) -> Game<'static> {
        let table = Table::builtin();
        let map = table.maps().iter().find(|m| m.title.starts_with(title)).expect("a map of the table");
        Game { table, map, sides: Vec::new() }
    }

    #[test]
    fn orders_cover_every_other_base() {
        assert_eq!(permutations(&[1, 2, 3]).len(), 6);
        assert_eq!(permutations(&[4]), vec![vec![4]]);
        let g = game("Radeon");
        for base in &g.map.bases {
            let search = g.search(base.number, UnitType::PROBE).expect("Radeon is measured for workers");
            let mut seen: Vec<u8> = search.sightings.iter().map(|s| s.base).collect();
            seen.sort_unstable();
            let others: Vec<u8> = g.map.bases.iter().map(|b| b.number).filter(|&n| n != base.number).collect();
            assert_eq!(seen, others);
            assert!(search.sightings.windows(2).all(|w| w[0].frames < w[1].frames));
            assert!(search.average <= search.sightings.last().unwrap().frames);
        }
    }

    #[test]
    fn the_first_look_is_the_straight_trip() {
        let g = game("Radeon");
        let search = g.search(1, UnitType::SCV).unwrap();
        let first = search.sightings[0];
        assert_eq!(Some(first.frames), g.seen(1, first.base, UnitType::SCV));
    }

    #[test]
    fn the_last_base_needs_no_look() {
        let s = |frames| Sighting { base: 1, frames };
        assert_eq!(average_until_known(&[s(900)]), 0);
        // Three bases: the enemy is known at 900, 1,500, or at 1,500 by elimination.
        assert_eq!(average_until_known(&[s(900), s(1500), s(2400)]), 1300);
    }

    #[test]
    fn bases_lie_as_their_mains() {
        let g = game("Radeon");
        for a in &g.map.bases {
            for b in g.map.bases.iter().filter(|b| b.number != a.number) {
                let r = g.relation(a.number, b.number).unwrap();
                assert_eq!(Some(r), g.relation(b.number, a.number), "the relation goes both ways");
                // Facing clock positions (12 and 6, 3 and 9...) are never side by side on these maps.
                if (i16::from(a.clock) - i16::from(b.clock)).abs() == 6 {
                    assert_ne!(r, Relation::Horizontal, "{} and {}", a.clock, b.clock);
                }
            }
        }
    }

    #[test]
    fn points_belong_to_the_nearest_base() {
        let g = game("Radeon");
        let base = &g.map.bases[0];
        assert_eq!(base_near(g.map, base.main), Some(base.number));
        assert_eq!(base_near(g.map, base.natural), Some(base.number));
        let centre = Position { x: u32::from(g.map.width) * 16, y: u32::from(g.map.height) * 16 };
        assert_eq!(base_near(g.map, centre), None);
        let targets = [base.natural, g.map.bases[1].main, g.map.bases[1].natural, centre, g.map.bases[2].main];
        assert_eq!(visits(g.map, Some(base.number), targets.into_iter()), vec![g.map.bases[1].number, g.map.bases[2].number]);
    }

    #[test]
    fn a_scout_that_went_straight_matches_the_straight_trip() {
        let g = game("Radeon");
        let side = Side { slot_index: 0, race: Race::Protoss, base: Some(1), scouts: vec![Scout { left: 1000, visits: vec![2, 3] }] };
        let straight = g.review(&side, 2).unwrap();
        assert_eq!(straight.seen, straight.straight);
        let detour = g.review(&side, 3).unwrap();
        assert!(detour.seen.unwrap() > detour.straight.unwrap());
        let never = g.review(&side, 4).unwrap();
        assert_eq!(never.seen, None);
    }
}
