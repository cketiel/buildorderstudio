//! TBL string tables (`docs/engine/formats/tbl.md`).

use crate::{Error, Result};

/// Decodes a TBL file into its strings (FMT-TBL-001–005). Each string is cut at its first byte 0.
pub fn parse(b: &[u8]) -> Result<Vec<String>> {
    let n = u16::from_le_bytes([*b.first().ok_or(Error::Format("tbl: empty"))?, *b.get(1).ok_or(Error::Format("tbl: empty"))?]) as usize;
    let offsets: Vec<usize> = (0..n)
        .map(|i| b.get(2 + i * 2..4 + i * 2).map(|s| u16::from_le_bytes([s[0], s[1]]) as usize).ok_or(Error::Format("tbl: offsets")))
        .collect::<Result<_>>()?;
    Ok(offsets
        .iter()
        .map(|&o| {
            let s = b.get(o..).unwrap_or(&[]);
            let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
            String::from_utf8_lossy(&s[..end]).into_owned()
        })
        .collect())
}
