//! Ladder maps the program knows: how to recognise them and the travel times measured on them.
//!
//! A map is recognised by its [`MapId`], a fingerprint of its terrain and its units, so a replay finds the
//! data of the map it was played on, whatever the map is called. The times were measured beforehand, by
//! simulation, and ship inside the program as tables (`data/*.tsv`); nothing is simulated here. A
//! [`Game`] puts a replay on its map: where each player started, the fastest order to look for the enemy,
//! how the first scout did and how long an attack takes.
//!
//! | Module | Purpose |
//! | --- | --- |
//! | [`card`] | [`Card`]: author, description and ladder file of a known map |
//! | [`fingerprint`] | [`MapId`]: the fingerprint of a map's `CHK` |
//! | [`game`] | [`Game`]: a replay on its map, and the times that matter to it |
//! | [`map_file`] | [`MapFile`]: a map file (`.scm`, `.scx`), without a game |
//! | [`routes`] | [`Routes`]: every trip between the mains and the naturals of a map, unit by unit |
//! | [`table`] | [`Table`]: the known maps, their bases and the travel times and paths between them |
//! | [`terrain`] | [`Terrain`]: any map seen from above, to draw it |
//!
//! Times are in frames at Fastest speed (42 ms each), counted from a single move order. Between mains a
//! ground unit may have been sent through waypoints when that was faster ([`Waypoints`]); a trip the
//! simulation could not measure faithfully is kept, without a time, as [`Outcome::Unreliable`] or
//! [`Outcome::Unreached`].

pub mod card;
mod chk;
pub mod fingerprint;
pub mod game;
pub mod map_file;
mod mpq;
mod pack;
pub mod routes;
pub mod table;
pub mod terrain;

pub use card::{Card, LadderFile};
pub use fingerprint::MapId;
pub use game::{Game, Relation, Scout, ScoutReview, Search, Side, Sighting};
pub use map_file::MapFile;
pub use routes::{Routes, Spot, Stop, Walk, landing};
pub use table::{Base, Error, KnownMap, Outcome, Route, Table, Travel, Waypoints};
pub use terrain::{GEYSER, Neutral, Terrain};
