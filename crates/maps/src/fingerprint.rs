//! The fingerprint of a map: which map a `CHK` is, whatever its name or its texts say.
//!
//! It is the SHA-256 of the sections that decide where units can go (`DIM `, `ERA `, `MTXM`, `UNIT`), in
//! the order of the file, each with its name and length. A replay carries the same `CHK` as the map file,
//! so both give the same fingerprint; a version of the map with other terrain gives another.

use std::fmt;
use std::str::FromStr;

/// Sections that make up the fingerprint (FMT-CHK-011, FMT-CHK-012, FMT-CHK-015, FMT-CHK-016).
const SECTIONS: [&[u8; 4]; 4] = [b"DIM ", b"ERA ", b"MTXM", b"UNIT"];

/// Bytes of the digest kept: 64 bits tell maps apart.
const ID_BYTES: usize = 8;

/// The fingerprint of a map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MapId([u8; ID_BYTES]);

impl MapId {
    /// The fingerprint of a map's `CHK` (from a map file or from a replay).
    pub fn of_chk(chk: &[u8]) -> MapId {
        let mut kept = Vec::new();
        let mut rest = chk;
        // FMT-CHK-001 and FMT-CHK-002: an 8-byte header, then the data, cut at the end of the file.
        while let Some((name, after)) = rest.split_first_chunk::<4>()
            && let Some((length, after)) = after.split_first_chunk::<4>()
        {
            rest = after;
            // A negative length is an empty section.
            let Ok(length) = usize::try_from(i32::from_le_bytes(*length)) else { continue };
            let (data, after) = rest.split_at(length.min(rest.len()));
            rest = after;
            if SECTIONS.contains(&name) {
                kept.extend_from_slice(name);
                kept.extend_from_slice(&u32::try_from(data.len()).unwrap_or(u32::MAX).to_le_bytes());
                kept.extend_from_slice(data);
            }
        }
        let digest = support::sha256::hex(&kept);
        let mut id = [0; ID_BYTES];
        for (byte, pair) in id.iter_mut().zip(digest.as_bytes().as_chunks::<2>().0) {
            *byte = hex_byte(*pair).unwrap_or(0);
        }
        MapId(id)
    }
}

impl fmt::Display for MapId {
    /// Sixteen lowercase hexadecimal digits.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

/// Text that is not sixteen hexadecimal digits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseMapIdError;

impl fmt::Display for ParseMapIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a map fingerprint is 16 hexadecimal digits")
    }
}

impl std::error::Error for ParseMapIdError {}

impl FromStr for MapId {
    type Err = ParseMapIdError;

    fn from_str(text: &str) -> Result<MapId, ParseMapIdError> {
        let (pairs, rest) = text.as_bytes().as_chunks::<2>();
        if pairs.len() != ID_BYTES || !rest.is_empty() {
            return Err(ParseMapIdError);
        }
        let mut id = [0; ID_BYTES];
        for (byte, pair) in id.iter_mut().zip(pairs) {
            *byte = hex_byte(*pair).ok_or(ParseMapIdError)?;
        }
        Ok(MapId(id))
    }
}

/// The byte two hexadecimal digits stand for.
fn hex_byte(pair: [u8; 2]) -> Option<u8> {
    let digit = |c: u8| char::from(c).to_digit(16).and_then(|d| u8::try_from(d).ok());
    Some(digit(pair[0])? << 4 | digit(pair[1])?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section(name: [u8; 4], data: &[u8]) -> Vec<u8> {
        [name.as_slice(), &u32::try_from(data.len()).unwrap().to_le_bytes(), data].concat()
    }

    #[test]
    fn texts_do_not_change_the_fingerprint() {
        let terrain = [section(*b"DIM ", &[64, 0, 64, 0]), section(*b"MTXM", &[1, 2, 3, 4])].concat();
        let named = [terrain.clone(), section(*b"STR ", b"Fighting Spirit")].concat();
        let renamed = [section(*b"STR ", b"Other name"), terrain.clone()].concat();
        assert_eq!(MapId::of_chk(&named), MapId::of_chk(&renamed));
        let changed = [section(*b"DIM ", &[64, 0, 64, 0]), section(*b"MTXM", &[1, 2, 3, 5])].concat();
        assert_ne!(MapId::of_chk(&terrain), MapId::of_chk(&changed));
    }

    #[test]
    fn a_repeated_section_counts_every_time() {
        let once = section(*b"MTXM", &[1, 2]);
        let twice = [once.clone(), section(*b"MTXM", &[3, 4])].concat();
        assert_ne!(MapId::of_chk(&once), MapId::of_chk(&twice));
    }

    #[test]
    fn reads_back_what_it_writes() {
        let id = MapId::of_chk(&section(*b"DIM ", &[128, 0, 128, 0]));
        assert_eq!(id.to_string().len(), 16);
        assert_eq!(id.to_string().parse::<MapId>(), Ok(id));
        assert_eq!("0123".parse::<MapId>(), Err(ParseMapIdError));
        assert_eq!("zz23456789abcdef".parse::<MapId>(), Err(ParseMapIdError));
    }
}
