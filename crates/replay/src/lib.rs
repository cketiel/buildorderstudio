//! StarCraft: Brood War replay (`.rep`) reader and build order extractor.
//!
//! The pipeline has three stages, each in its own module:
//!
//! 1. [`container`] detects the replay family and decompresses the sections.
//! 2. [`header`] decodes the game header and the player slots.
//! 3. [`build_order`] walks the [`commands`] stream and turns production
//!    commands into a per-player build order, using lightweight heuristics to
//!    flag orders the game would have rejected.
//!
//! The other modules hold the game's data ([`ids`], [`data`], [`game_tables`]) and rules ([`tech`]).
//!
//! [`parse`] runs the whole pipeline on a replay already loaded in memory.
//!
//! ```no_run
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let data = std::fs::read("game.rep")?;
//! let build = replay::parse(&data)?;
//! for player in &build.players {
//!     println!("{}: {} events", player.player.name, player.events.len());
//! }
//! # Ok(())
//! # }
//! ```

#![forbid(unsafe_code)]

pub mod build_order;
mod code_pages;
pub mod commands;
pub mod container;
pub mod data;
pub mod decompress;
pub mod effects;
// Generated, one entry per line: kept as the generator writes it.
#[rustfmt::skip]
pub mod game_tables;
pub mod game_types;
pub mod header;
pub mod ids;
pub mod position;
pub mod scout;
mod selection;
pub mod tech;
pub mod text;

/// Parses a complete replay held in memory and returns its build order.
///
/// # Errors
///
/// An [`Error`] if it is not a replay this reader knows, or it is damaged.
pub fn parse(data: &[u8]) -> Result<build_order::BuildOrder> {
    let sections = container::read_sections(data)?;
    let header = header::parse_header(&sections)?;
    Ok(build_order::build(sections.format, header, &sections.commands))
}

/// Errors returned by the reader.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The file ends before the length its structures declare.
    Truncated,
    /// The file is not a replay, or uses an unknown format.
    UnknownFormat,
    /// A compressed chunk could not be decompressed.
    Decompress(Codec),
    /// The structures are inconsistent (impossible sizes or counts).
    Malformed(&'static str),
}

/// Compression codec of a replay chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    /// PKWARE DCL implode, used before patch 1.18.
    Dcl,
    /// zlib, used by StarCraft: Remastered (1.18 and later).
    Zlib,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Truncated => f.write_str("the file is truncated"),
            Error::UnknownFormat => f.write_str("not a StarCraft replay, or an unknown replay format"),
            Error::Decompress(Codec::Dcl) => f.write_str("corrupt compressed data (classic format)"),
            Error::Decompress(Codec::Zlib) => f.write_str("corrupt compressed data (Remastered format)"),
            Error::Malformed(what) => write!(f, "malformed replay: {what}"),
        }
    }
}

impl std::error::Error for Error {}

/// Result type used throughout the crate.
pub type Result<T> = std::result::Result<T, Error>;
