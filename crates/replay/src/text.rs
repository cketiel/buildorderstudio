//! Decoding of the text fields stored in a replay.
//!
//! Replays do not record their text encoding, so it is guessed in this order:
//!
//! 1. valid UTF-8 (Remastered and some older replays);
//! 2. strict EUC-KR / CP949 (Korean replays);
//! 3. CP1252 (Western replays).
//!
//! The guess for Korean is strict on purpose: any character that is not a Korean letter or ASCII means
//! the text was Western. "ëä" is a valid EUC-KR pair, for example, that would decode to "陰".
//!
//! StarCraft colour codes (control bytes) are removed at the end.

use crate::code_pages::{decode_korean, decode_western};

/// Returns the bytes of a NUL-terminated C string stored in a fixed-width field.
pub fn c_bytes(field: &[u8]) -> &[u8] {
    let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
    &field[..end]
}

/// Decodes a header text field of unknown encoding.
pub fn decode(raw: &[u8]) -> String {
    let s = match std::str::from_utf8(raw) {
        Ok(s) => s.to_owned(),
        Err(_) => decode_korean(raw).unwrap_or_else(|| decode_western(raw)),
    };
    strip_color_codes(s)
}

/// Decodes text that must be UTF-8 (Remastered). Invalid sequences, such as a
/// title cut in the middle of a character, are dropped.
pub fn decode_utf8(raw: &[u8]) -> String {
    strip_color_codes(String::from_utf8_lossy(raw).replace('\u{FFFD}', ""))
}

/// Removes StarCraft colour codes, which are control characters.
fn strip_color_codes(mut s: String) -> String {
    s.retain(|c| c >= ' ');
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_each_encoding() {
        assert_eq!(decode("Tëäm".as_bytes()), "Tëäm");
        assert_eq!(decode(&[b'T', 0xEB, 0xE4, b'm']), "Tëäm");
        // "투혼" encoded as EUC-KR.
        assert_eq!(decode(&[0xC5, 0xF5, 0xC8, 0xA5]), "투혼");
        assert_eq!(decode(&[0x03, b'A', 0x06, b'B']), "AB");
    }
}
