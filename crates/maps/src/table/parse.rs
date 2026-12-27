//! Reading the tab-separated tables.

use super::{Base, KnownMap, Outcome, Path, Route, Table, Travel, Waypoints};
use crate::MapId;
use replay::ids::UnitType;
use replay::position::Position;
use std::fmt;
use std::str::FromStr;

/// Names the tables give the units measured.
const UNITS: [(&str, UnitType); 11] = [
    ("SCV", UnitType::SCV),
    ("Drone", UnitType::DRONE),
    ("Probe", UnitType::PROBE),
    ("Marine", UnitType::MARINE),
    ("Vulture", UnitType::VULTURE),
    ("Siege Tank", UnitType::SIEGE_TANK),
    ("Zealot", UnitType::ZEALOT),
    ("Dragoon", UnitType::DRAGOON),
    ("Zergling", UnitType::ZERGLING),
    ("Hydralisk", UnitType::HYDRALISK),
    ("Overlord", UnitType::OVERLORD),
];

/// A line of a table that cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    /// The table: `maps`, `bases`, `times` or `paths`.
    pub table: &'static str,
    /// Its line, from 1.
    pub line: usize,
    /// What is wrong with it.
    pub reason: &'static str,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.tsv, line {}: {}", self.table, self.line, self.reason)
    }
}

impl std::error::Error for Error {}

/// Reads the tables into one.
pub(super) fn tables(maps: &str, bases: &str, times: &str, paths: &str) -> Result<Table, Error> {
    let mut known = Vec::new();
    for row in rows("maps", maps) {
        let mut fields = row.fields(5)?;
        known.push(KnownMap {
            id: fields.parse("a fingerprint of 16 hexadecimal digits")?,
            title: fields.text().to_string(),
            aka: fields.text().to_string(),
            width: fields.parse("a width in tiles")?,
            height: fields.parse("a height in tiles")?,
            bases: Vec::new(),
        });
    }
    for row in rows("bases", bases) {
        let mut fields = row.fields(8)?;
        let id: MapId = fields.parse("a fingerprint of 16 hexadecimal digits")?;
        let base = Base {
            number: fields.parse("a base number")?,
            clock: fields.parse("a clock position")?,
            main: Position { x: fields.parse("a position")?, y: fields.parse("a position")? },
            natural: Position { x: fields.parse("a position")?, y: fields.parse("a position")? },
            natural_confirmed: match fields.text() {
                "confirmed" => true,
                "" => false,
                _ => return Err(row.error("the natural is `confirmed` or empty")),
            },
        };
        let map = known.iter_mut().find(|m| m.id == id).ok_or_else(|| row.error("a map missing from maps.tsv"))?;
        map.bases.push(base);
    }
    let mut travels = Vec::new();
    for row in rows("times", times) {
        let mut fields = row.fields(10)?;
        let map: MapId = fields.parse("a fingerprint of 16 hexadecimal digits")?;
        let route = match fields.text() {
            "main-main" => Route::MainToMain,
            "nat-nat" => Route::NaturalToNatural,
            "main-nat" => Route::MainToOwnNatural,
            _ => return Err(row.error("the route is `main-main`, `nat-nat` or `main-nat`")),
        };
        let from = fields.parse("a base number")?;
        let to = fields.parse("a base number")?;
        let unit = unit(&row, fields.text())?;
        let seen: Option<u32> = fields.optional("a number of frames")?;
        let arrived: Option<u32> = fields.optional("a number of frames")?;
        let length: Option<u32> = fields.optional("a length in pixels")?;
        let via = match fields.text() {
            "" => Waypoints::None,
            "naturals" => Waypoints::Naturals,
            "centre" => Waypoints::Centre,
            _ => return Err(row.error("the waypoints are empty, `naturals` or `centre`")),
        };
        let outcome = match (fields.text(), arrived, length) {
            ("ok", Some(arrived), Some(length)) => Outcome::Arrived { seen, arrived, length },
            ("unreliable", None, _) => Outcome::Unreliable,
            ("unreached", None, _) => Outcome::Unreached,
            _ => return Err(row.error("an `ok` trip has a time and a length; `unreliable` and `unreached` have no time")),
        };
        if !known.iter().any(|m| m.id == map) {
            return Err(row.error("a map missing from maps.tsv"));
        }
        travels.push(Travel { map, route, from, to, unit, via, outcome });
    }
    let mut recorded = Vec::new();
    for row in rows("paths", paths) {
        let mut fields = row.fields(5)?;
        let path = Path {
            map: fields.parse("a fingerprint of 16 hexadecimal digits")?,
            from: fields.parse("a base number")?,
            to: fields.parse("a base number")?,
            unit: unit(&row, fields.text())?,
            points: fields.text().split(' ').map(point).collect::<Option<_>>().ok_or_else(|| row.error("points as `x,y`"))?,
        };
        if path.points.len() < 2 {
            return Err(row.error("a path has at least two points"));
        }
        if !known.iter().any(|m| m.id == path.map) {
            return Err(row.error("a map missing from maps.tsv"));
        }
        recorded.push(path);
    }
    Ok(Table { maps: known, travels, paths: recorded })
}

/// The unit with this name.
fn unit(row: &Row<'_>, name: &str) -> Result<UnitType, Error> {
    UNITS.iter().find(|u| u.0 == name).map(|u| u.1).ok_or_else(|| row.error("a unit not measured"))
}

/// A position written as `x,y`.
fn point(text: &str) -> Option<Position> {
    let (x, y) = text.split_once(',')?;
    Some(Position { x: x.parse().ok()?, y: y.parse().ok()? })
}

/// A line of a table that is not a comment.
struct Row<'a> {
    table: &'static str,
    line: usize,
    text: &'a str,
}

/// The rows of a table, skipping comments and empty lines.
fn rows<'a>(table: &'static str, text: &'a str) -> impl Iterator<Item = Row<'a>> {
    text.lines().enumerate().filter(|(_, line)| !line.is_empty() && !line.starts_with('#')).map(move |(i, line)| Row {
        table,
        line: i + 1,
        text: line,
    })
}

impl<'a> Row<'a> {
    fn error(&self, reason: &'static str) -> Error {
        Error { table: self.table, line: self.line, reason }
    }

    /// Its fields, which must be `count`.
    fn fields(&self, count: usize) -> Result<Fields<'a, '_>, Error> {
        let values: Vec<&str> = self.text.split('\t').collect();
        if values.len() != count {
            return Err(self.error("a wrong number of columns"));
        }
        Ok(Fields { row: self, values: values.into_iter() })
    }
}

/// The fields of a row, read in order.
struct Fields<'a, 'r> {
    row: &'r Row<'a>,
    values: std::vec::IntoIter<&'a str>,
}

impl<'a> Fields<'a, '_> {
    /// The next field as text. The number of fields was checked when the row was split.
    fn text(&mut self) -> &'a str {
        self.values.next().unwrap_or_default()
    }

    /// The next field as a value; `what` says what it should be.
    fn parse<T: FromStr>(&mut self, what: &'static str) -> Result<T, Error> {
        self.text().parse().map_err(|_| self.row.error(what))
    }

    /// The next field as a value, or nothing when it is empty.
    fn optional<T: FromStr>(&mut self, what: &'static str) -> Result<Option<T>, Error> {
        match self.text() {
            "" => Ok(None),
            text => text.parse().map(Some).map_err(|_| self.row.error(what)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: &str = "# id\ttitle\taka\twidth\theight\n0123456789abcdef\tTest 1.0\t\t64\t64\n";
    const BASES: &str = "0123456789abcdef\t1\t1\t1800\t200\t1700\t600\t\n0123456789abcdef\t2\t7\t200\t1800\t300\t1400\tconfirmed\n";

    #[test]
    fn reads_every_kind_of_trip() {
        let times = "0123456789abcdef\tmain-main\t1\t2\tProbe\t900\t950\t4500\t\tok\n\
                     0123456789abcdef\tmain-main\t2\t1\tDragoon\t\t\t\tcentre\tunreliable\n\
                     0123456789abcdef\tnat-nat\t1\t2\tSiege Tank\t\t\t\t\tunreached\n";
        let table = Table::parse(MAP, BASES, times, "").unwrap();
        let id = table.maps()[0].id;
        assert_eq!(table.maps()[0].bases.len(), 2);
        assert!(table.maps()[0].bases[1].natural_confirmed);
        let probe = table.travel(id, Route::MainToMain, 1, 2, UnitType::PROBE).unwrap();
        assert_eq!((probe.seen(), probe.arrived()), (Some(900), Some(950)));
        let dragoon = table.travel(id, Route::MainToMain, 2, 1, UnitType::DRAGOON).unwrap();
        assert_eq!((dragoon.outcome, dragoon.via), (Outcome::Unreliable, Waypoints::Centre));
        assert_eq!(table.travel(id, Route::NaturalToNatural, 1, 2, UnitType::SIEGE_TANK).unwrap().outcome, Outcome::Unreached);
    }

    #[test]
    fn says_which_line_is_wrong() {
        let error = Table::parse(MAP, BASES, "# header\n0123456789abcdef\tmain-main\t1\t2\tCarrier\t\t1\t1\t\tok\n", "").unwrap_err();
        assert_eq!(error, Error { table: "times", line: 2, reason: "a unit not measured" });
        let error = Table::parse(MAP, BASES, "0123456789abcdef\tmain-main\t1\t2\tProbe\t\t\t\t\tok\n", "").unwrap_err();
        assert_eq!(error.line, 1);
        let error = Table::parse(MAP, "fedcba9876543210\t1\t1\t1\t1\t1\t1\t\n", "", "").unwrap_err();
        assert_eq!(error.reason, "a map missing from maps.tsv");
        assert_eq!(Table::parse(MAP, BASES, "x\ty\n", "").unwrap_err().reason, "a wrong number of columns");
        let error = Table::parse(MAP, BASES, "", "0123456789abcdef\t1\t2\tProbe\t10,20 30\n").unwrap_err();
        assert_eq!(error, Error { table: "paths", line: 1, reason: "points as `x,y`" });
        assert_eq!(Table::parse(MAP, BASES, "", "0123456789abcdef\t1\t2\tProbe\t10,20\n").unwrap_err().line, 1);
    }
}
