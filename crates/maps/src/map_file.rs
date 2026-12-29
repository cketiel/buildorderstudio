//! A StarCraft map file (`.scm`, `.scx`): the map as players share it, without a game played on it.
//!
//! It is an archive with the map's `CHK` inside, the same a replay carries, so a map file and a replay of it
//! have the same [`MapId`](crate::MapId).

use std::fmt;

use crate::chk::sections;
use crate::{Terrain, mpq};

/// The map's `CHK` in the archive.
const SCENARIO: &str = "staredit\\scenario.chk";

/// Why a map file could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// It is not a map file: there is no archive, or no map in it.
    NotAMap,
    /// The archive is cut short or its data makes no sense.
    Damaged,
    /// The map is packed with a method that is not known.
    UnknownCompression(u8),
    /// The map has no valid size.
    InvalidSize,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotAMap => f.write_str("not a StarCraft map file"),
            Error::Damaged => f.write_str("the map file is damaged"),
            Error::UnknownCompression(method) => write!(f, "the map is packed with an unknown method ({method:#04x})"),
            Error::InvalidSize => f.write_str("the map has no valid size"),
        }
    }
}

impl std::error::Error for Error {}

/// What a map file holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapFile {
    /// The name the map gives itself, without colour codes; empty when it has none.
    pub title: String,
    /// The map seen from above.
    pub terrain: Terrain,
}

impl MapFile {
    /// Reads a map file from its bytes.
    ///
    /// # Errors
    ///
    /// [`Error`] tells why it could not be read.
    pub fn read(data: &[u8]) -> Result<MapFile, Error> {
        let chk = mpq::read(data, SCENARIO)?;
        let terrain = Terrain::of_chk(&chk).ok_or(Error::InvalidSize)?;
        Ok(MapFile { title: title(&chk).unwrap_or_default(), terrain })
    }
}

/// The name of a map: a text of its table (`STR `, or `STRx` in Remastered) that the `SPRP` section points to.
fn title(chk: &[u8]) -> Option<String> {
    let last = |name: &[u8; 4]| sections(chk).filter(|s| s.name == name).last().map(|s| s.data);
    let index = usize::from(u16::from_le_bytes(*last(b"SPRP")?.first_chunk::<2>()?));
    if index == 0 {
        return None;
    }
    let (texts, start) = if let Some(texts) = last(b"STRx") {
        (texts, usize::try_from(u32::from_le_bytes(*texts.get(index * 4..)?.first_chunk::<4>()?)).ok()?)
    } else {
        let texts = last(b"STR ")?;
        (texts, usize::from(u16::from_le_bytes(*texts.get(index * 2..)?.first_chunk::<2>()?)))
    };
    let title = replay::text::decode(replay::text::c_bytes(texts.get(start..)?));
    // Some names are framed and spaced with colour codes.
    let words: Vec<&str> = title.split_whitespace().collect();
    (!words.is_empty()).then(|| words.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mpq::tests::archive;

    fn section(name: &[u8], data: &[u8]) -> Vec<u8> {
        [name, &u32::try_from(data.len()).unwrap().to_le_bytes(), data].concat()
    }

    #[test]
    fn a_map_file_gives_its_name_and_its_ground() {
        let named = |texts: Vec<u8>| [section(b"DIM ", &[64, 0, 96, 0]), section(b"SPRP", &[1, 0, 0, 0]), texts].concat();
        let old = named(section(b"STR ", b"\x01\0\x04\0\x04K\x03nockOut  1.4\0"));
        let new = named(section(b"STRx", b"\x01\0\0\0\x08\0\0\0\x04K\x03nockOut  1.4\0"));
        for chk in [old, new] {
            let map = MapFile::read(&archive(SCENARIO, &chk, 0)).unwrap();
            assert_eq!((map.title.as_str(), map.terrain.width(), map.terrain.height()), ("KnockOut 1.4", 64, 96));
        }
    }

    #[test]
    fn what_is_not_a_map_says_so() {
        assert_eq!(MapFile::read(b"not a map"), Err(Error::NotAMap));
        assert_eq!(MapFile::read(&archive("other", b"", 0)), Err(Error::NotAMap));
        assert_eq!(MapFile::read(&archive(SCENARIO, b"nothing", 0)), Err(Error::InvalidSize));
        let nameless = section(b"DIM ", &[64, 0, 64, 0]);
        assert_eq!(MapFile::read(&archive(SCENARIO, &nameless, 0)).unwrap().title, "");
    }
}
