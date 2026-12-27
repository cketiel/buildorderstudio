//! Ladder maps the program knows: how to recognise them and the travel times measured on them.
//!
//! A map is recognised by its [`MapId`], a fingerprint of its terrain and its units, so a replay finds the
//! data of the map it was played on, whatever the map is called. The times were measured beforehand, by
//! simulation, and ship inside the program as three tables (`data/*.tsv`); nothing is simulated here.
//!
//! | Module | Purpose |
//! | --- | --- |
//! | [`fingerprint`] | [`MapId`]: the fingerprint of a map's `CHK` |
//! | [`table`] | [`Table`]: the known maps, their bases and the travel times between them |
//!
//! Times are in frames at Fastest speed (42 ms each), counted from a single move order. Between mains a
//! ground unit may have been sent through waypoints when that was faster ([`Waypoints`]); a trip the
//! simulation could not measure faithfully is kept, without a time, as [`Outcome::Unreliable`] or
//! [`Outcome::Unreached`].

pub mod fingerprint;
pub mod table;

pub use fingerprint::MapId;
pub use table::{Base, Error, KnownMap, Outcome, Route, Table, Travel, Waypoints};
