//! The map the positions of a build order are for, and how positions and flights are written.

use std::fmt::Write as _;

use replay::build_order::{Flight, FlightAction, Item};
use replay::position::{Position, TilePosition};

use super::{BoFile, item_from_name, item_name};

/// Header keys: the map's fingerprint and the start locations, in pixels.
const MAP: &str = "map-id";
const START: &str = "start";
const ENEMY_START: &str = "enemy-start";

/// The map of the tiles of the steps, and where the players started on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileMap {
    /// The map's fingerprint, as text.
    pub map: String,
    /// The start location of the player.
    pub start: Position,
    /// The start location of the opponent, when it is known.
    pub enemy_start: Option<Position>,
}

impl BoFile {
    /// The map of the tiles of the steps, if the file has them.
    pub fn tile_map(&self) -> Option<TileMap> {
        let position = |key| self.values(key).next().and_then(|v| parse_position(&v));
        Some(TileMap { map: self.values(MAP).next()?, start: position(START)?, enemy_start: position(ENEMY_START) })
    }

    /// Says which map the tiles of the steps are for, and where the players started.
    pub fn set_tile_map(&mut self, on: &TileMap) {
        self.set_values(MAP, &[&on.map]);
        self.set_values(START, &[&position_text(on.start)]);
        let enemy = on.enemy_start.map(position_text);
        self.set_values(ENEMY_START, enemy.as_deref().as_slice());
    }
}

pub(super) fn position_text(at: Position) -> String {
    format!("{},{}", at.x, at.y)
}

pub(super) fn parse_position(text: &str) -> Option<Position> {
    // Positions of a map take 16 bits.
    let number = |text: &str| text.trim().parse::<u16>().ok().map(u32::from);
    let (x, y) = text.split_once(',')?;
    Some(Position { x: number(x)?, y: number(y)? })
}

/// Writes a section of buildings lifted off and landed: `12345 lift 1264,560` and `12400 land Barracks 41,50`.
pub(super) fn write_flights(out: &mut String, section: &str, flights: &[Flight]) {
    if flights.is_empty() {
        return;
    }
    let _ = writeln!(out, "\n[{section}]");
    for flight in flights {
        let _ = match flight.action {
            FlightAction::LiftOff { at } => writeln!(out, "{} lift {}", flight.frame, position_text(at)),
            FlightAction::Land { building, tile } => {
                writeln!(out, "{} land {} {},{}", flight.frame, item_name(Item::Building(building), 0), tile.x, tile.y)
            }
        };
    }
}

/// Reads a line of [`write_flights`].
pub(super) fn parse_flight(line: &str) -> Option<Flight> {
    let (frame, rest) = line.split_once(' ')?;
    let (action, rest) = rest.trim().split_once(' ')?;
    let action = match action {
        "lift" => FlightAction::LiftOff { at: parse_position(rest)? },
        "land" => {
            let (name, at) = rest.trim().rsplit_once(' ')?;
            let (Item::Building(building), _) = item_from_name(name)? else { return None };
            let (x, y) = at.split_once(',')?;
            FlightAction::Land { building, tile: TilePosition::new(x.parse().ok()?, y.parse().ok()?) }
        }
        _ => return None,
    };
    Some(Flight { frame: frame.parse().ok()?, action })
}
