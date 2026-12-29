//! `.bo` files: one player's build order, as UTF-8 text (see
//! `docs/FILE-FORMATS.md`).
//!
//! ```text
//! BuildOrderStudio build-order 1
//! title = Krasnov - Apolo
//! race = Protoss
//! matchup = PvZ
//!
//! [steps]
//! # time  frame  supply  item  | note
//! 0:50    1197   8/9     Pylon
//! 2:03    2941   12/17   Zealot  | First Zealot to the natural
//! ```
//!
//! A step's `time` is only for people reading the file: the `frame` is the
//! exact moment, and the time is written again from it on save. Completion
//! frames are not stored: they come from the game's production times.
//! Keys and sections this version does not know are kept as they are.

use std::fmt;

use replay::build_order::Flight;
use replay::header::Race;

use crate::field::{escape, unescape};

mod clock;
mod contributor;
mod from_replay;
mod lines;
mod names;
mod place;
mod read;
mod rules;
mod step;
mod supply;
mod tile_map;
mod variation;
mod view;
mod write;

use names::item_race;

pub use clock::{clock, parse_clock};
pub use contributor::Contributor;
pub use names::{
    COLORS, SCOUTING, build_time, color_from_name, color_name, default_name, file_name, generic_player, item_from_name, item_name,
    race_from_name, race_name,
};
pub use place::Place;
pub use rules::{StepMove, VariationMoves};
pub use step::{Anchor, Step};
pub use supply::{SupplyWarning, parse_supply, supply_text};
pub use tile_map::TileMap;
pub use variation::{Variation, variation_title};

pub(crate) use supply::supply_delta;

/// Signature on the first line.
const MAGIC: &str = "BuildOrderStudio build-order";
/// Newest version of the format: it is read, and so are the older ones. A file is written in the oldest one
/// that holds it, so an older application still opens it when it can.
pub const VERSION: u32 = 2;
/// The version that added the places and the tiles of the steps.
const VERSION_PLACES: u32 = 2;
/// File extension.
pub const EXTENSION: &str = "bo";

/// Why a `.bo` file could not be read. Lines are numbered from 1.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The first line is not a build order signature.
    NotBuildOrder,
    /// Written by a newer version of the format.
    NewerVersion(u32),
    /// A step that cannot be understood (line number).
    BadStep(usize),
    /// An item name that is not a unit, building, tech or upgrade (line number).
    UnknownItem(usize, String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotBuildOrder => f.write_str("not a build order file"),
            Error::NewerVersion(version) => write!(f, "written by a newer version (format {version})"),
            Error::BadStep(line) => write!(f, "line {line}: a step that cannot be understood"),
            Error::UnknownItem(line, name) => write!(f, "line {line}: unknown item {name:?}"),
        }
    }
}

impl std::error::Error for Error {}

/// Where a build order comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Origin {
    /// Written by hand.
    #[default]
    Scratch,
    /// Saved from a replay and untouched: the replay's own orders.
    Replay,
    /// Saved from a replay and changed afterwards: no longer the replay's
    /// original values.
    Edited,
}

impl Origin {
    fn key(self) -> &'static str {
        match self {
            Origin::Scratch => "scratch",
            Origin::Replay => "replay",
            Origin::Edited => "edited",
        }
    }
}

/// A build order file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoFile {
    /// Where it comes from.
    pub origin: Origin,
    /// Its title.
    pub title: String,
    /// Race of the player.
    pub race: Option<Race>,
    /// The matchup, as `PvZ`.
    pub matchup: String,
    /// Player whose orders these are.
    pub player: String,
    /// Map it was played on.
    pub map: String,
    /// Replay the build order comes from (its file name).
    pub replay: String,
    /// Length of the game it comes from, in frames (0 = unknown).
    pub length: u32,
    /// Its tags, separated by commas.
    pub tags: String,
    /// Notes on the whole build order.
    pub notes: String,
    /// Its steps, in time order.
    pub steps: Vec<Step>,
    /// Its buildings lifted off and landed, in time order (only from a replay).
    pub flights: Vec<Flight>,
    /// Colour of the player (palette index, see [`COLORS`]).
    pub color: Option<u32>,
    /// The other player of the game, if the file holds both: its name
    /// (`player`), race, colour and steps; its other fields stay empty.
    pub opponent: Option<Box<BoFile>>,
    /// Other lines of steps, in file order (see [`Variation`]).
    pub variations: Vec<Variation>,
    /// The help that explains the build order, in Markdown, per language
    /// code (`[help es]`), in file order. The official database keeps its
    /// help in `help/<lang>/builds/<id>.md` instead.
    pub help: Vec<(String, String)>,
    /// Header lines with keys this version does not know, kept as they are.
    extra_keys: Vec<(String, String)>,
    /// Sections this version does not know, kept as they are.
    extra_sections: String,
}

impl BoFile {
    /// A line of steps of a race, and nothing else.
    pub(crate) fn from_steps(race: Race, steps: Vec<Step>) -> BoFile {
        BoFile { race: Some(race), steps, ..BoFile::default() }
    }

    /// Values of a header key this version keeps as it is (database
    /// fields such as `id`, `alias` or `counters`), in file order.
    pub fn values<'a>(&'a self, key: &'a str) -> impl Iterator<Item = String> + 'a {
        self.extra_keys.iter().filter(move |(k, _)| k == key).map(|(_, v)| unescape(v))
    }

    /// Replaces the values of a kept header key (see [`Self::values`]).
    /// They take the place of the first old value, so the file keeps its order.
    pub fn set_values(&mut self, key: &str, values: &[&str]) {
        let at = self.extra_keys.iter().position(|(k, _)| k == key).unwrap_or(self.extra_keys.len());
        let before = self.extra_keys[..at].iter().filter(|(k, _)| k == key).count();
        self.extra_keys.retain(|(k, _)| k != key);
        let at = at - before;
        let new: Vec<(String, String)> = values.iter().map(|v| (key.to_owned(), escape(v))).collect();
        self.extra_keys.splice(at..at, new);
    }

    /// The people credited on the build order (`contributor` keys), in
    /// file order: the original author first.
    pub fn contributors(&self) -> Vec<Contributor> {
        self.values("contributor").filter_map(|v| Contributor::parse(&v)).collect()
    }

    /// Credits someone, after the existing contributors.
    pub fn add_contributor(&mut self, c: &Contributor) {
        let mut all: Vec<String> = self.values("contributor").collect();
        all.push(c.text());
        self.set_values("contributor", &all.iter().map(String::as_str).collect::<Vec<_>>());
    }

    /// The help in a language, if the file has it.
    pub fn help_in(&self, lang: &str) -> Option<&str> {
        self.help.iter().find(|(l, _)| l == lang).map(|(_, t)| t.as_str())
    }
    /// A file of one player with nothing in it yet.
    pub fn new_player(name: &str, race: Race, color: u32) -> BoFile {
        BoFile { player: name.trim().to_owned(), race: Some(race), color: Some(color), ..Default::default() }
    }

    /// The opponent, created empty if the file has none yet.
    pub fn opponent_mut(&mut self) -> &mut BoFile {
        self.opponent.get_or_insert_with(Box::default)
    }

    /// Number of players the file holds (1 or 2).
    pub fn sides(&self) -> usize {
        1 + usize::from(self.opponent.is_some())
    }

    /// A player of the file: 0 = its own, 1 = the opponent.
    pub fn side(&self, i: usize) -> &BoFile {
        match (&self.opponent, i) {
            (Some(o), 1) => o,
            _ => self,
        }
    }

    /// A player of the file, to change it: 0 = its own, 1 = the opponent.
    pub fn side_mut(&mut self, i: usize) -> &mut BoFile {
        if i == 0 || self.opponent.is_none() {
            return self;
        }
        self.opponent_mut()
    }

    /// The matchup the players' races give ("`PvZ`"), or the first race and
    /// "vX" when there is no opponent.
    pub fn races_matchup(&self) -> String {
        let me = self.race().letter();
        match &self.opponent {
            Some(o) => format!("{me}v{}", o.race().letter()),
            None => format!("{me}vX"),
        }
    }

    /// The opponent's race: the opponent's own, or the one the matchup names.
    pub fn opponent_race(&self) -> Race {
        // Their header, else the matchup's second letter (ZvP: Protoss).
        let from_matchup = match self.matchup.as_bytes().get(2).map(u8::to_ascii_uppercase) {
            Some(b'P') => Some(Race::Protoss),
            Some(b'T') => Some(Race::Terran),
            Some(b'Z') => Some(Race::Zerg),
            _ => None,
        };
        self.opponent.as_ref().map(|o| o.race()).or(from_matchup).unwrap_or(self.race())
    }

    /// The race: the one written, or the one of the items.
    pub fn race(&self) -> Race {
        self.race.unwrap_or_else(|| self.steps.iter().find_map(|s| item_race(s.item)).unwrap_or(Race::Other(0xff)))
    }
}

#[cfg(test)]
mod tests;
