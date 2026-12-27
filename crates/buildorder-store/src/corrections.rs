//! Correction suggestions for a line of a database, from a folder of replays.

use std::fmt;
use std::path::Path;

use buildorder::bo::{BoFile, Step};
use buildorder::corrections::{Played, Suggestion, suggest};
use buildorder::similarity::{self, WINDOW};

use crate::database::Database;
use crate::identify::identify;

/// Why there are no suggestions for a line.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The database has no build order with this id.
    UnknownBuildOrder(String),
    /// The build order has no variation with this id.
    UnknownVariation {
        /// Id of the build order.
        build: String,
        /// Id of the variation.
        line: String,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::UnknownBuildOrder(build) => write!(f, "{build}: not in the database"),
            Error::UnknownVariation { build, line } => write!(f, "{build}: no variation {line}"),
        }
    }
}

impl std::error::Error for Error {}

/// The suggestions for a line.
#[derive(Debug, Clone, PartialEq)]
pub struct LineSuggestions {
    /// The line's steps, the ones the suggestions are for.
    pub steps: Vec<Step>,
    /// What the replays suggest.
    pub suggestions: Vec<Suggestion>,
}

/// The replays of `folder` that follow `build` (its `line`, "" for the main
/// line) with at least `min`, and the suggestions they give.
///
/// # Errors
///
/// An [`Error`] if the database does not have that build order or variation.
pub fn for_line(folder: &Path, db: &Database, build: &str, line: &str, min: f64) -> Result<LineSuggestions, Error> {
    let entry = db.get(build).ok_or_else(|| Error::UnknownBuildOrder(build.to_owned()))?;
    if !line.is_empty() && entry.bo.variation(line).is_none() {
        return Err(Error::UnknownVariation { build: build.to_owned(), line: line.to_owned() });
    }
    let steps = entry.bo.line((!line.is_empty()).then_some(line));
    let rows = identify(folder, db, Some(build), min);
    let mut played = Vec::new();
    for r in rows.iter().filter(|r| r.found.iter().any(|m| m.line == line)) {
        let Ok(bytes) = std::fs::read(&r.path) else { continue };
        let Ok(rep) = replay::parse(&bytes) else { continue };
        let own = BoFile::from_replay(&rep, r.index, "");
        played.push(Played { label: format!("{} ({})", r.replay, r.player), orders: similarity::orders(&own.steps, WINDOW) });
    }
    let suggestions = suggest(&steps, &played);
    Ok(LineSuggestions { steps, suggestions })
}
