//! The known maps, their bases and the travel times measured between them.
//!
//! The data ships inside the program as three tab-separated tables, read once:
//!
//! | File | One row per |
//! | --- | --- |
//! | `data/maps.tsv` | map: fingerprint, title, other name, size in tiles |
//! | `data/bases.tsv` | start location: number, clock position, main and natural |
//! | `data/times.tsv` | map, route, origin, destination and unit |
//!
//! Lines starting with `#` are comments; each file's first comment names its columns.

mod parse;

use crate::MapId;
use replay::ids::UnitType;
use replay::position::Position;
use std::sync::OnceLock;

pub use parse::Error;

/// A map the table knows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownMap {
    /// Its fingerprint.
    pub id: MapId,
    /// The name the map gives itself, as a replay shows it.
    pub title: String,
    /// The name players know it by, when the title is in another script (`투혼 1.4` is Fighting Spirit);
    /// empty otherwise.
    pub aka: String,
    /// Width in tiles.
    pub width: u16,
    /// Height in tiles.
    pub height: u16,
    /// Its start locations, numbered from 1.
    pub bases: Vec<Base>,
}

/// A start location and its natural expansion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Base {
    /// Number of the base in its map, from 1.
    pub number: u8,
    /// Its position on a clock face seen from the centre of the map, as players name it (1 to 12).
    pub clock: u8,
    /// Centre of the start location's town hall.
    pub main: Position,
    /// Centre of the town hall at the natural expansion.
    pub natural: Position,
    /// Whether players were seen taking the natural there, in replays. When not, it is the base with a
    /// geyser nearest the main by ground.
    pub natural_confirmed: bool,
}

/// Where a trip goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Route {
    /// From a main to another main.
    MainToMain,
    /// From a natural to another natural.
    NaturalToNatural,
    /// From a main to its own natural.
    MainToOwnNatural,
}

/// The way a unit was sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Waypoints {
    /// One move order straight to the destination.
    None,
    /// Through the own natural and then the enemy's natural.
    Naturals,
    /// Through the centre of the map.
    Centre,
}

/// What a trip gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The unit got there.
    Arrived {
        /// Frame the unit first saw the destination's town hall site; only measured for workers and
        /// Overlords going to a main.
        seen: Option<u32>,
        /// Frame the unit reached the edge of the destination's town hall site.
        arrived: u32,
        /// Pixels it went.
        length: u32,
    },
    /// The unit got there, but on a path far longer than the shortest one: a fault of the simulation, not
    /// the game, so no time is given.
    Unreliable,
    /// The unit never got there; still to be checked in the game.
    Unreached,
}

/// One trip of one unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Travel {
    /// Map it was measured on.
    pub map: MapId,
    /// Where it goes.
    pub route: Route,
    /// Number of the base it leaves.
    pub from: u8,
    /// Number of the base it goes to; the same as `from` for [`Route::MainToOwnNatural`].
    pub to: u8,
    /// The unit.
    pub unit: UnitType,
    /// The way it was sent.
    pub via: Waypoints,
    /// What it gave.
    pub outcome: Outcome,
}

impl Travel {
    /// Frames to arrive, when the trip was measured.
    pub fn arrived(&self) -> Option<u32> {
        match self.outcome {
            Outcome::Arrived { arrived, .. } => Some(arrived),
            Outcome::Unreliable | Outcome::Unreached => None,
        }
    }

    /// Frames to see the destination, when that was measured.
    pub fn seen(&self) -> Option<u32> {
        match self.outcome {
            Outcome::Arrived { seen, .. } => seen,
            Outcome::Unreliable | Outcome::Unreached => None,
        }
    }
}

/// The known maps and their travel times.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    maps: Vec<KnownMap>,
    travels: Vec<Travel>,
}

/// The tables that ship with the program.
const MAPS: &str = include_str!("../data/maps.tsv");
const BASES: &str = include_str!("../data/bases.tsv");
const TIMES: &str = include_str!("../data/times.tsv");

impl Table {
    /// The table that ships with the program.
    ///
    /// # Panics
    ///
    /// Never in a released program: the tests read the same tables.
    pub fn builtin() -> &'static Table {
        static TABLE: OnceLock<Table> = OnceLock::new();
        TABLE.get_or_init(|| Table::parse(MAPS, BASES, TIMES).expect("the built-in tables are checked by the tests"))
    }

    /// Reads the three tables.
    ///
    /// # Errors
    ///
    /// The first line that cannot be read, with the file and the reason.
    pub fn parse(maps: &str, bases: &str, times: &str) -> Result<Table, Error> {
        parse::tables(maps, bases, times)
    }

    /// Every known map, in the order of the table.
    pub fn maps(&self) -> &[KnownMap] {
        &self.maps
    }

    /// The map with this fingerprint.
    pub fn map(&self, id: MapId) -> Option<&KnownMap> {
        self.maps.iter().find(|m| m.id == id)
    }

    /// Every trip measured on a map.
    pub fn travels(&self, id: MapId) -> impl Iterator<Item = &Travel> {
        self.travels.iter().filter(move |t| t.map == id)
    }

    /// One trip: a unit from a base to another on a map.
    pub fn travel(&self, id: MapId, route: Route, from: u8, to: u8, unit: UnitType) -> Option<&Travel> {
        self.travels(id).find(|t| t.route == route && t.from == from && t.to == to && t.unit == unit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_builtin_tables_are_read_and_consistent() {
        let table = Table::parse(MAPS, BASES, TIMES).unwrap();
        assert_ne!(table.maps().len(), 0);
        for map in table.maps() {
            assert!(map.bases.len() >= 2, "{}: fewer than two bases", map.title);
            let numbers: Vec<u8> = map.bases.iter().map(|b| b.number).collect();
            assert_eq!(numbers, (1..=u8::try_from(map.bases.len()).unwrap()).collect::<Vec<_>>(), "{}", map.title);
            for base in &map.bases {
                assert!((1..=12).contains(&base.clock));
                assert!(base.main.x < u32::from(map.width) * 32 && base.main.y < u32::from(map.height) * 32);
                assert!(base.natural.x < u32::from(map.width) * 32 && base.natural.y < u32::from(map.height) * 32);
            }
            // Every pair of bases has its trips, for every unit, both ways.
            let count = map.bases.len();
            let between = table.travels(map.id).filter(|t| t.route == Route::MainToMain).count();
            assert_eq!(between % (count * (count - 1)), 0, "{}", map.title);
            assert!(table.travels(map.id).all(|t| usize::from(t.from) <= count && usize::from(t.to) <= count));
        }
        let fingerprints: std::collections::HashSet<MapId> = table.maps().iter().map(|m| m.id).collect();
        assert_eq!(fingerprints.len(), table.maps().len(), "a map twice");
    }

    #[test]
    fn seeing_comes_before_arriving() {
        for travel in &Table::builtin().travels {
            if let Outcome::Arrived { seen: Some(seen), arrived, length } = travel.outcome {
                assert!(seen <= arrived, "{travel:?}");
                assert!(length > 0, "{travel:?}");
            }
        }
    }

    #[test]
    fn workers_move_at_the_same_speed() {
        // SCV, Drone and Probe share their top speed (`flingy.dat`): about 4.7 pixels a frame on a long trip.
        for travel in Table::builtin().travels.iter().filter(|t| t.route == Route::MainToMain) {
            if let Outcome::Arrived { arrived, length, .. } = travel.outcome
                && [UnitType::SCV, UnitType::DRONE, UnitType::PROBE].contains(&travel.unit)
            {
                let speed = f64::from(length) / f64::from(arrived);
                assert!((4.5..5.0).contains(&speed), "{travel:?}: {speed:.2} pixels a frame");
            }
        }
    }
}
