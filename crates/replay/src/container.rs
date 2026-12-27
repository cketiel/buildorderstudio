//! Physical layout of a replay: format detection, sections and chunks.
//!
//! A section is laid out as:
//!
//! - checksum (`u32`);
//! - chunk count (`u32`);
//! - for each chunk, its length (`u32`) followed by its bytes.
//!
//! Each chunk yields at most 8,192 decompressed bytes. A chunk whose length
//! equals the number of bytes it must yield is stored raw. All integers are
//! little-endian.

use crate::decompress::{decompress_dcl, decompress_zlib};
use crate::{Error, Result};

/// Replay family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Up to 1.16.x: `reRS` signature, PKWARE DCL compression.
    Legacy,
    /// Remastered 1.18–1.20: `reRS` signature, zlib compression.
    Scr118,
    /// Remastered 1.21 and later: `seRS` signature, zlib and extension sections.
    Scr121,
}

/// The decompressed sections the reader needs.
#[derive(Debug)]
pub struct Sections {
    /// Replay family.
    pub format: Format,
    /// Game header, always [`HEADER_SIZE`] bytes.
    pub header: Vec<u8>,
    /// The complete command stream.
    pub commands: Vec<u8>,
    /// Remastered long player names table ([`NAMES_SIZE`] bytes), if present.
    pub names: Option<Vec<u8>>,
    /// The map (CHK data).
    pub map: Vec<u8>,
    /// Size of the unit table: 1,700, or what a Remastered `LMTS` extension sets (up to 3,400).
    pub unit_limit: u32,
}

/// Size of the decompressed game header.
pub const HEADER_SIZE: usize = 633;
/// Units in the game's unit table when no `LMTS` extension raises it.
pub const DEFAULT_UNIT_LIMIT: u32 = 1700;
/// Remastered 1.21 extensions after the long names table: identifier and decompressed size. An extension is
/// its identifier (`u32`), a size (`u32`) and a section.
const EXTENSIONS: [(&[u8; 4], usize); 5] = [(b"SKIN", 0x15e0), (b"LMTS", 0x1c), (b"BFIX", 0x08), (b"CCLR", 0xc0), (b"GCFG", 0x19)];
/// Offset of the unit limit in an `LMTS` extension (after the image, sprite and lone sprite limits).
const LMTS_UNITS: usize = 12;

/// Size of the Remastered long names table (12 slots of 96 bytes).
pub const NAMES_SIZE: usize = 1152;
/// First byte of every zlib stream of a replay.
const ZLIB_FIRST_BYTE: u8 = 0x78;
/// Maximum decompressed size of a single chunk.
const CHUNK_OUT: usize = 8192;
/// Defensive limit for declared section sizes. The commands of a very long
/// game are around 1 MB.
const MAX_SECTION: usize = 64 * 1024 * 1024;

/// Bounds-checked read cursor over the replay bytes.
struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn u32(&mut self) -> Result<usize> {
        Ok(u32::from_le_bytes(self.array()?) as usize)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        let bytes = self.data.get(self.pos..).and_then(|b| b.first_chunk()).ok_or(Error::Truncated)?;
        self.pos += N;
        Ok(*bytes)
    }

    fn bytes(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.pos.checked_add(n).ok_or(Error::Truncated)?;
        let s = self.data.get(self.pos..end).ok_or(Error::Truncated)?;
        self.pos = end;
        Ok(s)
    }

    /// Reads a section that decompresses to exactly `size` bytes.
    fn section(&mut self, size: usize, codec: Format) -> Result<Vec<u8>> {
        if size > MAX_SECTION {
            return Err(Error::Malformed("section size too large"));
        }
        if size == 0 && self.next_is_size_section() {
            // Some old replays omit an empty section altogether.
            return Ok(Vec::new());
        }
        let _checksum = self.u32()?;
        let count = self.u32()?;
        if size == 0 {
            // An empty section may still declare empty chunks: skip them.
            for _ in 0..count {
                let len = self.u32()?;
                self.bytes(len)?;
            }
            return Ok(Vec::new());
        }
        if count == 0 || count > size.div_ceil(CHUNK_OUT) {
            return Err(Error::Malformed("impossible chunk count"));
        }
        let mut out = Vec::with_capacity(size);
        for _ in 0..count {
            let expected = (size - out.len()).min(CHUNK_OUT);
            let len = self.u32()?;
            let chunk = self.bytes(len)?;
            if len == expected {
                out.extend_from_slice(chunk);
            } else {
                let data = match codec {
                    Format::Legacy => decompress_dcl(chunk)?,
                    Format::Scr118 | Format::Scr121 => decompress_zlib(chunk)?,
                };
                if data.len() != expected {
                    return Err(Error::Malformed("unexpected decompressed chunk size"));
                }
                out.extend_from_slice(&data);
            }
        }
        if out.len() != size {
            return Err(Error::Malformed("incomplete section"));
        }
        Ok(out)
    }

    /// Tells whether the next section is a size section (one raw 4-byte chunk).
    fn next_is_size_section(&self) -> bool {
        let at = |i: usize| self.data.get(self.pos + i..).and_then(|b| b.first_chunk()).map(|b| u32::from_le_bytes(*b));
        at(4) == Some(1) && at(8) == Some(4)
    }

    /// Reads the 4-byte size section (`u32`) that precedes another section.
    fn size_section(&mut self, codec: Format) -> Result<usize> {
        let b = self.section(4, codec)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    }
}

/// Reads the sections the build order needs from a complete replay in memory.
///
/// # Errors
///
/// An [`Error`] if it is not a replay, or a section the build order needs is damaged.
pub fn read_sections(data: &[u8]) -> Result<Sections> {
    let mut r = Reader { data, pos: 0 };

    // Signature: a raw 4-byte section.
    let id = r.section(4, Format::Legacy)?;
    let mut format = match &id[..] {
        b"reRS" => Format::Legacy,
        b"seRS" => Format::Scr121,
        _ => return Err(Error::UnknownFormat),
    };
    let ext_offset = if format == Format::Scr121 { Some(r.u32()?) } else { None };

    // Both `reRS` families share the signature. They differ in the codec of
    // the first header chunk: zlib streams start with 0x78.
    if format == Format::Legacy {
        let first = data.get(r.pos + 12).copied().ok_or(Error::Truncated)?;
        let len = data.get(r.pos + 8..).and_then(|b| b.first_chunk()).ok_or(Error::Truncated)?;
        let len = u32::from_le_bytes(*len) as usize;
        if first == ZLIB_FIRST_BYTE && len != HEADER_SIZE {
            format = Format::Scr118;
        }
    }

    let header = r.section(HEADER_SIZE, format)?;
    let commands_size = r.size_section(format)?;
    let commands = r.section(commands_size, format)?;
    let chk_size = r.size_section(format)?;
    let map = r.section(chk_size, format)?;

    // Remastered appends a long names table after the map. In 1.21+ it sits
    // before the extensions offset; in 1.18–1.20 it is whatever follows, if
    // anything does.
    let names = match format {
        Format::Legacy => None,
        Format::Scr121 => match ext_offset {
            Some(off) if r.pos < off => Some(r.section(NAMES_SIZE, format)?),
            _ => None,
        },
        Format::Scr118 => r.section(NAMES_SIZE, format).ok(),
    };

    let mut unit_limit = DEFAULT_UNIT_LIMIT;
    if format == Format::Scr121 {
        if let Some(off) = ext_offset {
            r.pos = r.pos.max(off);
        }
        // Extensions are optional: a damaged one ends the reading without failing the replay.
        while let (Ok(id), Ok(raw)) = (r.array::<4>(), r.u32()) {
            let ext = match EXTENSIONS.iter().find(|(name, _)| **name == id) {
                Some(&(_, size)) => r.section(size, format),
                None => r.bytes(raw).map(<[u8]>::to_vec),
            };
            let Ok(ext) = ext else { break };
            if &id == b"LMTS"
                && let Some(units) = ext.get(LMTS_UNITS..).and_then(|b| b.first_chunk())
            {
                unit_limit = u32::from_le_bytes(*units);
            }
        }
    }

    Ok(Sections { format, header, commands, names, map, unit_limit })
}
