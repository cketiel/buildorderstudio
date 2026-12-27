//! TBL string tables (`docs/engine/formats/tbl.md`).

use crate::{Error, Result};

/// Decodes a TBL file into its strings (FMT-TBL-001–005). Each string is cut at its first byte 0.
///
/// # Errors
///
/// [`Error::Format`] if the file ends before its table of offsets.
pub fn parse(bytes: &[u8]) -> Result<Vec<String>> {
    let (count, rest) = bytes.split_first_chunk().ok_or(Error::Format("tbl: empty"))?;
    let count = usize::from(u16::from_le_bytes(*count));
    let offsets = rest.get(..count * 2).ok_or(Error::Format("tbl: offsets"))?;
    Ok(offsets.as_chunks().0.iter().map(|b| string_at(bytes, usize::from(u16::from_le_bytes(*b)))).collect())
}

fn string_at(bytes: &[u8], offset: usize) -> String {
    let text = bytes.get(offset..).unwrap_or_default();
    let end = text.iter().position(|&b| b == 0).unwrap_or(text.len());
    String::from_utf8_lossy(&text[..end]).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_each_string_at_its_first_zero() {
        let file = b"\x02\x00\x06\x00\x09\x00ab\0cd\0";
        assert_eq!(parse(file).unwrap(), ["ab", "cd"]);
    }

    #[test]
    fn rejects_a_file_shorter_than_its_offsets() {
        assert!(parse(b"").is_err());
        assert!(parse(b"\x05\x00\x06\x00").is_err());
    }
}
