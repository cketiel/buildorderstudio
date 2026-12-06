//! Decoding of the text fields stored in a replay.
//!
//! Replays do not record their text encoding, so it is guessed in this order:
//!
//! 1. valid UTF-8 (Remastered and some older replays);
//! 2. strict EUC-KR / CP949 (Korean replays);
//! 3. CP1252 (Western replays).
//!
//! Code page conversions use the Windows `MultiByteToWideChar` function, so no
//! conversion tables or extra crates are needed. StarCraft colour codes
//! (control bytes) are removed at the end.

/// Returns the bytes of a NUL-terminated C string stored in a fixed-width field.
pub fn c_bytes(field: &[u8]) -> &[u8] {
    let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
    &field[..end]
}

/// Decodes a header text field of unknown encoding.
pub fn decode(raw: &[u8]) -> String {
    let s = match std::str::from_utf8(raw) {
        Ok(s) => s.to_owned(),
        Err(_) => is_strict_euc_kr(raw)
            .then(|| code_page(raw, 949))
            .filter(|k| k.chars().all(|c| c.is_ascii() || is_hangul(c)))
            .unwrap_or_else(|| code_page(raw, 1252)),
    };
    strip_color_codes(s)
}

/// Decodes text that must be UTF-8 (Remastered). Invalid sequences, such as a
/// title cut in the middle of a character, are dropped.
pub fn decode_utf8(raw: &[u8]) -> String {
    strip_color_codes(String::from_utf8_lossy(raw).replace('\u{FFFD}', ""))
}

/// Accepts only ASCII and byte pairs in the EUC-KR range (0xA1–0xFE).
///
/// This is stricter than CP949 on purpose, so Western text is not mistaken
/// for Korean.
fn is_strict_euc_kr(raw: &[u8]) -> bool {
    let mut i = 0;
    let mut wide = false;
    while i < raw.len() {
        let b = raw[i];
        if b < 0x80 {
            i += 1;
        } else if (0xA1..=0xFE).contains(&b) && raw.get(i + 1).is_some_and(|t| (0xA1..=0xFE).contains(t)) {
            wide = true;
            i += 2;
        } else {
            return false;
        }
    }
    wide
}

/// Korean syllables and jamo.
///
/// If EUC-KR yields anything else (hanja, for example) the text was almost
/// certainly CP1252: "ëä" is a valid EUC-KR pair that decodes to "陰".
fn is_hangul(c: char) -> bool {
    matches!(c, '\u{AC00}'..='\u{D7A3}' | '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}')
}

/// Removes StarCraft colour codes, which are control characters.
fn strip_color_codes(mut s: String) -> String {
    s.retain(|c| c >= ' ');
    s
}

/// Converts `raw` from the Windows code page `cp` to a `String`.
#[cfg(windows)]
fn code_page(raw: &[u8], cp: u32) -> String {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MultiByteToWideChar(cp: u32, flags: u32, src: *const u8, src_len: i32, dst: *mut u16, dst_len: i32) -> i32;
    }
    if raw.is_empty() {
        return String::new();
    }
    let mut buf = [0u16; 128];
    // SAFETY: both pointers and lengths are valid; header text fields are
    // shorter than 128 bytes and the input is clamped to that length anyway.
    let n = unsafe { MultiByteToWideChar(cp, 0, raw.as_ptr(), raw.len().min(128) as i32, buf.as_mut_ptr(), 128) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// Fallback for other platforms: treats the bytes as Latin-1.
#[cfg(not(windows))]
fn code_page(raw: &[u8], _cp: u32) -> String {
    raw.iter().map(|&b| b as char).collect()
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
