//! Every trip between the mains and the naturals of a map: how long each unit takes, how far it goes and the
//! way it follows.
//!
//! The trips were measured beforehand by simulation and ship in `data/routes.bin` (`docs/FILE-FORMATS.md`), a
//! few kilobytes a map; a map's are unpacked the first time they are asked for.
//!
//! The units of a size follow nearly the same way, so two shapes are kept for each trip: that of a Zealot and
//! that of a Dragoon.

use std::sync::OnceLock;

use replay::effects;
use replay::ids::UnitType;
use replay::position::Position;

use crate::MapId;
use crate::pack::{self, Packed};
use crate::table::{Outcome, Path, Route, Travel, Waypoints};

/// The ground units measured, in the order of the file, without and with the upgrade that makes them faster.
const UNITS: [(UnitType, bool); 26] = [
    (UnitType::ZEALOT, false),
    (UnitType::ZEALOT, true),
    (UnitType::DRAGOON, false),
    (UnitType::PROBE, false),
    (UnitType::HIGH_TEMPLAR, false),
    (UnitType::DARK_TEMPLAR, false),
    (UnitType::ARCHON, false),
    (UnitType::REAVER, false),
    (UnitType::SCV, false),
    (UnitType::MARINE, false),
    (UnitType::FIREBAT, false),
    (UnitType::MEDIC, false),
    (UnitType::VULTURE, false),
    (UnitType::VULTURE, true),
    (UnitType::SIEGE_TANK, false),
    (UnitType::GOLIATH, false),
    (UnitType::DRONE, false),
    (UnitType::ZERGLING, false),
    (UnitType::ZERGLING, true),
    (UnitType::HYDRALISK, false),
    (UnitType::HYDRALISK, true),
    (UnitType::LURKER, false),
    (UnitType::ULTRALISK, false),
    (UnitType::ULTRALISK, true),
    (UnitType::DEFILER, false),
    (UnitType::INFESTED_TERRAN, false),
];

/// The units that fly, in the order of the file, without and with the upgrade that makes them faster.
const FLYERS: [(UnitType, bool); 21] = [
    (UnitType::WRAITH, false),
    (UnitType::DROPSHIP, false),
    (UnitType::SCIENCE_VESSEL, false),
    (UnitType::VALKYRIE, false),
    (UnitType::BATTLECRUISER, false),
    (UnitType::OVERLORD, false),
    (UnitType::OVERLORD, true),
    (UnitType::MUTALISK, false),
    (UnitType::SCOURGE, false),
    (UnitType::QUEEN, false),
    (UnitType::GUARDIAN, false),
    (UnitType::DEVOURER, false),
    (UnitType::SHUTTLE, false),
    (UnitType::SHUTTLE, true),
    (UnitType::OBSERVER, false),
    (UnitType::OBSERVER, true),
    (UnitType::CORSAIR, false),
    (UnitType::SCOUT, false),
    (UnitType::SCOUT, true),
    (UnitType::CARRIER, false),
    (UnitType::ARBITER, false),
];

/// How near the centre of a town hall's site a unit has got to it, in pixels: 40 from its edge.
const REACH_X: f64 = 104.0;
const REACH_Y: f64 = 88.0;

/// Where a unit that flies from a place to another gets to the edge of its site, in a straight line.
pub fn landing(from: Position, to: Position) -> Position {
    let (dx, dy) = (f64::from(from.x) - f64::from(to.x), f64::from(from.y) - f64::from(to.y));
    // The part of the way that is left when it gets there.
    let left = (REACH_X / dx.abs()).min(REACH_Y / dy.abs()).min(1.0);
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "between two positions of the map")]
    let at = |to: u32, d: f64| (f64::from(to) + d * left).round() as u32;
    Position { x: at(to.x, dx), y: at(to.y, dy) }
}

/// The units the replay panel compares, in its order: the workers first.
const COMPARED: [UnitType; 10] = [
    UnitType::SCV,
    UnitType::DRONE,
    UnitType::PROBE,
    UnitType::MARINE,
    UnitType::VULTURE,
    UnitType::SIEGE_TANK,
    UnitType::ZEALOT,
    UnitType::DRAGOON,
    UnitType::ZERGLING,
    UnitType::HYDRALISK,
];
/// The workers, in the order their sightings are kept.
const WORKERS: [UnitType; 3] = [UnitType::SCV, UnitType::DRONE, UnitType::PROBE];
/// Numbers kept for each pair of bases: seen, arrived and length of each worker and of the Overlord between
/// mains, then arrived and length of the Overlord between naturals.
const SCOUT_NUMBERS: usize = 14;

/// A number that was not measured.
const NONE: u16 = u16::MAX;
/// From this width, in pixels, a unit follows the way of the Dragoon.
const LARGE_FROM: u16 = 28;

/// One of the two places of a base that trips join.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Spot {
    /// The start location.
    Main,
    /// Its natural expansion.
    Natural,
}

/// The end of a trip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Stop {
    /// Number of the base, from 1.
    pub base: u8,
    /// Which of its two places.
    pub spot: Spot,
}

impl Stop {
    /// Its place in the file: the main and the natural of each base, one after another.
    fn index(self) -> usize {
        usize::from(self.base.saturating_sub(1)) * 2 + usize::from(self.spot == Spot::Natural)
    }
}

/// How long a trip is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Walk {
    /// Frames from the move order until the unit reaches the edge of the town hall's site.
    pub frames: u32,
    /// Pixels it goes.
    pub length: u32,
    /// It was measured going the other way: from the destination to the origin.
    pub reversed: bool,
}

/// The trips of one map.
#[derive(Debug, PartialEq, Eq)]
pub struct Routes {
    bases: usize,
    /// Two ways for each pair of places; empty when none was good.
    ways: Vec<Vec<Position>>,
    /// Frames and pixels for each unit and pair of places.
    walks: Vec<Option<Measure>>,
    /// Frames for each unit that flies and pair of places.
    flights: Vec<u16>,
    travels: Vec<Travel>,
    paths: Vec<Path>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Measure {
    frames: u16,
    length: u16,
}

impl Routes {
    /// The trips of a map, when they were measured.
    pub fn of(id: MapId) -> Option<&'static Routes> {
        let entry = builtin().iter().find(|e| e.packed.id == id)?;
        entry.routes.get_or_init(|| Routes::read(id, &entry.packed.unpack()?)).as_ref()
    }

    /// Reads a map's trips; `None` when they are damaged.
    fn read(id: MapId, data: &[u8]) -> Option<Routes> {
        let (&bases, mut rest) = data.split_first()?;
        let bases = usize::from(bases);
        let places = bases * 2;
        let pairs = places * places.checked_sub(1)?;
        let mut ways = Vec::with_capacity(pairs * 2);
        for _ in 0..pairs * 2 {
            let (&count, after) = rest.split_first()?;
            let (points, after) = after.split_at_checked(usize::from(count) * 4)?;
            let point = |p: &[u8; 4]| Position { x: u16::from_le_bytes([p[0], p[1]]).into(), y: u16::from_le_bytes([p[2], p[3]]).into() };
            ways.push(points.as_chunks::<4>().0.iter().map(point).collect());
            rest = after;
        }
        let numbers: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|n| u16::from_le_bytes(*n)).collect();
        let count = pairs * UNITS.len();
        let (frames, numbers) = numbers.split_at_checked(count)?;
        let (lengths, scouts) = numbers.split_at_checked(count)?;
        let (scouts, flights) = scouts.split_at_checked(bases * bases.checked_sub(1)? * SCOUT_NUMBERS)?;
        if flights.len() != pairs * FLYERS.len() {
            return None;
        }
        let walks = frames.iter().zip(lengths).map(|(&frames, &length)| (frames != NONE).then_some(Measure { frames, length })).collect();
        let mut routes = Routes { bases, ways, walks, flights: flights.to_vec(), travels: Vec::new(), paths: Vec::new() };
        routes.travels = routes.compared(id, scouts);
        routes.paths = routes.worker_paths(id);
        Some(routes)
    }

    /// The trip of a ground unit between two places, with its speed upgrade or without. When it was not
    /// measured faithfully in that direction, the opposite one is given. `None` for a unit that flies, for one
    /// with no such upgrade and for a place that cannot be reached.
    pub fn walk(&self, from: Stop, to: Stop, unit: UnitType, faster: bool) -> Option<Walk> {
        let slot = UNITS.iter().position(|&u| u == (unit, faster))?;
        let measure = |from, to, reversed| {
            let Measure { frames, length } = (*self.walks.get(slot * self.pairs() + self.pair(from, to)?)?)?;
            Some(Walk { frames: frames.into(), length: length.into(), reversed })
        };
        measure(from, to, false).or_else(|| measure(to, from, true))
    }

    /// Frames a unit that flies takes between two places, from the move order until it reaches the edge of the
    /// town hall's site ([`landing`]). `None` for a ground unit and for one with no such upgrade.
    pub fn flight(&self, from: Stop, to: Stop, unit: UnitType, faster: bool) -> Option<u32> {
        let slot = FLYERS.iter().position(|&u| u == (unit, faster))?;
        let frames = *self.flights.get(slot * self.pairs() + self.pair(from, to)?)?;
        (frames != NONE).then(|| frames.into())
    }

    /// The way a ground unit follows between two places, from the first.
    pub fn way(&self, from: Stop, to: Stop, unit: UnitType) -> Option<Vec<Position>> {
        let large = effects::size(unit).is_some_and(|s| s.width >= LARGE_FROM);
        let kept = |from, to, large: bool| {
            let points = self.ways.get(self.pair(from, to)? * 2 + usize::from(large))?;
            (points.len() >= 2).then(|| points.clone())
        };
        let back = |large| {
            kept(to, from, large).map(|mut points| {
                points.reverse();
                points
            })
        };
        kept(from, to, large).or_else(|| back(large)).or_else(|| kept(from, to, !large)).or_else(|| back(!large))
    }

    /// The trips of the units the replay panel compares.
    pub(crate) fn travels(&self) -> &[Travel] {
        &self.travels
    }

    /// The ways of the workers between mains.
    pub(crate) fn paths(&self) -> &[Path] {
        &self.paths
    }

    fn pairs(&self) -> usize {
        self.bases * 2 * (self.bases * 2 - 1)
    }

    /// The index of a pair of places; `None` for the same place twice or a base that is not there.
    fn pair(&self, from: Stop, to: Stop) -> Option<usize> {
        let (from, to, places) = (from.index(), to.index(), self.bases * 2);
        (from != to && from < places && to < places).then(|| from * (places - 1) + to - usize::from(to > from))
    }

    fn compared(&self, map: MapId, scouts: &[u16]) -> Vec<Travel> {
        let mut out = Vec::new();
        let mut scouts = scouts.as_chunks::<SCOUT_NUMBERS>().0.iter();
        let stop = |base, spot| Stop { base, spot };
        let numbers = || 1..=u8::try_from(self.bases).unwrap_or(u8::MAX);
        let travel = |route, from, to, unit, outcome| Travel { map, route, from, to, unit, via: Waypoints::None, outcome };
        for from in numbers() {
            for worker in WORKERS {
                let walk = self.walk(stop(from, Spot::Main), stop(from, Spot::Natural), worker, false);
                out.push(travel(Route::MainToOwnNatural, from, from, worker, outcome(None, walk)));
            }
            for to in numbers().filter(|&to| to != from) {
                let Some(scout) = scouts.next() else { return out };
                for unit in COMPARED {
                    let seen = WORKERS.iter().position(|&w| w == unit).map(|i| &scout[i * 3..i * 3 + 3]);
                    let main = match seen {
                        Some(numbers) => scouted(Some(numbers[0]), numbers[1], numbers[2]),
                        None => outcome(None, self.walk(stop(from, Spot::Main), stop(to, Spot::Main), unit, false)),
                    };
                    out.push(travel(Route::MainToMain, from, to, unit, main));
                    if seen.is_none() {
                        let walk = self.walk(stop(from, Spot::Natural), stop(to, Spot::Natural), unit, false);
                        out.push(travel(Route::NaturalToNatural, from, to, unit, outcome(None, walk)));
                    }
                }
                let overlord = |route, trip| travel(route, from, to, UnitType::OVERLORD, trip);
                out.push(overlord(Route::MainToMain, scouted(Some(scout[9]), scout[10], scout[11])));
                out.push(overlord(Route::NaturalToNatural, scouted(None, scout[12], scout[13])));
            }
        }
        out
    }

    fn worker_paths(&self, map: MapId) -> Vec<Path> {
        self.travels
            .iter()
            .filter(|t| t.route == Route::MainToMain && WORKERS.contains(&t.unit) && t.arrived().is_some())
            .filter_map(|t| {
                let stop = |base| Stop { base, spot: Spot::Main };
                let points = self.way(stop(t.from), stop(t.to), t.unit)?;
                Some(Path { map, from: t.from, to: t.to, unit: t.unit, points })
            })
            .collect()
    }
}

fn outcome(seen: Option<u32>, walk: Option<Walk>) -> Outcome {
    walk.map_or(Outcome::Unreliable, |w| Outcome::Arrived { seen, arrived: w.frames, length: w.length })
}

fn scouted(seen: Option<u16>, arrived: u16, length: u16) -> Outcome {
    if arrived == NONE {
        return Outcome::Unreliable;
    }
    Outcome::Arrived { seen: seen.filter(|&s| s != NONE).map(u32::from), arrived: arrived.into(), length: length.into() }
}

/// A map of the file, read the first time it is needed.
struct Entry {
    packed: Packed<'static>,
    routes: OnceLock<Option<Routes>>,
}

fn builtin() -> &'static [Entry] {
    static ENTRIES: OnceLock<Vec<Entry>> = OnceLock::new();
    ENTRIES.get_or_init(|| {
        let packed = pack::entries(include_bytes!("../data/routes.bin")).unwrap_or_default();
        packed.into_iter().map(|packed| Entry { packed, routes: OnceLock::new() }).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Table;

    fn stops(bases: usize) -> Vec<Stop> {
        let numbers = 1..=u8::try_from(bases).unwrap();
        numbers.flat_map(|base| [Spot::Main, Spot::Natural].map(|spot| Stop { base, spot })).collect()
    }

    #[test]
    fn every_map_is_read_and_its_ways_join_its_places() {
        assert_ne!(builtin().len(), 0);
        for entry in builtin() {
            let map = Table::builtin().map(entry.packed.id).expect("a map of the table");
            let routes = Routes::of(map.id).unwrap_or_else(|| panic!("{}: damaged", map.title));
            assert_eq!(routes.bases, map.bases.len(), "{}", map.title);
            let place = |stop: Stop| {
                let base = map.bases[usize::from(stop.base) - 1];
                if stop.spot == Spot::Main { base.main } else { base.natural }
            };
            for from in stops(routes.bases) {
                for to in stops(routes.bases).into_iter().filter(|&to| to != from) {
                    let Some(points) = routes.way(from, to, UnitType::ZEALOT) else { continue };
                    let near = |at: &Position, stop| at.is_within(place(stop), 200);
                    assert!(near(&points[0], from) && near(points.last().unwrap(), to), "{}: {from:?} to {to:?}", map.title);
                }
            }
        }
    }

    #[test]
    fn faster_units_take_less_and_nobody_beats_the_speed_measured() {
        for entry in builtin() {
            let routes = Routes::of(entry.packed.id).unwrap();
            for from in stops(routes.bases) {
                for to in stops(routes.bases) {
                    for (unit, faster) in UNITS {
                        let Some(walk) = routes.walk(from, to, unit, faster) else { continue };
                        let motion = effects::motion(unit).unwrap();
                        let speed = if faster { motion.faster.as_ref().unwrap().speed } else { motion.normal };
                        let least = speed.frames_for(walk.length.into());
                        // A unit brakes for a moment at each corner of its way, and on flat ground, where the
                        // speeds were measured, a Vulture has more of them than on some maps: with its upgrade it averages
                        // up to 9.7 pixels a frame there, against 9.13.
                        assert!(f64::from(walk.frames) >= least * 0.91, "{unit:?} {walk:?}: {least:.0} frames at least");
                    }
                }
            }
        }
    }

    #[test]
    fn flights_take_what_their_speed_and_their_start_say() {
        let near = |a: Position, b: Position| f64::from(u32::try_from(a.distance_squared(b)).unwrap()).sqrt();
        for entry in builtin() {
            let map = Table::builtin().map(entry.packed.id).unwrap();
            let routes = Routes::of(map.id).unwrap();
            let place = |stop: Stop| {
                let base = map.bases[usize::from(stop.base) - 1];
                if stop.spot == Spot::Main { base.main } else { base.natural }
            };
            for from in stops(routes.bases) {
                for to in stops(routes.bases).into_iter().filter(|&to| to != from) {
                    for (unit, faster) in FLYERS {
                        let frames = routes.flight(from, to, unit, faster).unwrap_or_else(|| panic!("{}: {unit:?}", map.title));
                        let motion = effects::motion(unit).unwrap();
                        let speed = if faster { motion.faster.as_ref().unwrap().speed } else { motion.normal };
                        let length = near(place(from), landing(place(from), place(to)));
                        let expected = speed.frames_for(length) + effects::flight_delay(unit, faster).unwrap();
                        // The game rounds the speed of each direction: the slower the unit, the more it shows.
                        let slack = 3.0 + expected * 0.008;
                        assert!(
                            (f64::from(frames) - expected).abs() <= slack,
                            "{}: {unit:?} {from:?} {to:?} {frames} {expected}",
                            map.title
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_unit_that_flies_lands_at_the_edge_of_the_site() {
        let at = |x, y| Position { x, y };
        assert_eq!(landing(at(1000, 500), at(200, 500)), at(304, 500));
        assert_eq!(landing(at(200, 100), at(200, 900)), at(200, 812));
        assert_eq!(landing(at(200, 100), at(210, 110)), at(200, 100));
    }

    #[test]
    fn the_trips_agree_with_those_of_the_older_table() {
        let table = Table::builtin();
        let mut compared = 0;
        for map in table.maps() {
            let Some(routes) = Routes::of(map.id) else { continue };
            for old in table.travels(map.id).filter(|t| t.route == Route::NaturalToNatural) {
                let stop = |base| Stop { base, spot: Spot::Natural };
                let (Some(frames), Some(walk)) = (old.arrived(), routes.walk(stop(old.from), stop(old.to), old.unit, false)) else {
                    continue;
                };
                if !walk.reversed {
                    // The older table looked for the best way of every unit; here all follow those of two of them.
                    assert!(frames.abs_diff(walk.frames) <= frames / 50, "{}: {old:?} {walk:?}", map.title);
                    compared += 1;
                }
            }
        }
        assert_ne!(compared, 0);
    }

    #[test]
    fn damaged_trips_are_not_read() {
        let packed = &builtin()[0].packed;
        let data = packed.unpack().unwrap();
        assert!([0, 1, 100, data.len() - 2].iter().all(|&end| Routes::read(packed.id, &data[..end]).is_none()));
    }
}
