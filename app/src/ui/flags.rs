//! Flags of countries, embedded in the executable (packed by `scripts/make-flags.py`).
//!
//! `flags.bin`: the magic `BOFL`, the count (`u16`), then the three-letter code and the height (`u8`) of each flag,
//! then the deflated pixels: premultiplied BGRA, flag after flag.

use std::sync::OnceLock;

use players::country::Country;

static FILE: &[u8] = include_bytes!("../../../assets/flags/flags.bin");

/// Pixels of every flag from side to side.
pub(crate) const WIDTH: u32 = 40;

/// The flag of a country.
pub(crate) struct Flag {
    country: Country,
    pub height: u32,
    /// Premultiplied BGRA.
    pub bgra: Vec<u8>,
}

fn decode() -> Option<Vec<Flag>> {
    let (count, rest) = FILE.strip_prefix(b"BOFL")?.split_first_chunk::<2>()?;
    let (index, packed) = rest.split_at_checked(usize::from(u16::from_le_bytes(*count)) * 4)?;
    let pixels = miniz_oxide::inflate::decompress_to_vec(packed).ok()?;
    let mut rest = pixels.as_slice();
    let mut flags = Vec::new();
    for [code @ .., height] in index.as_chunks::<4>().0 {
        let height = u32::from(*height);
        let (bgra, after) = rest.split_at_checked((WIDTH * height * 4) as usize)?;
        flags.push(Flag { country: Country::from_code(std::str::from_utf8(code).ok()?)?, height, bgra: bgra.to_vec() });
        rest = after;
    }
    Some(flags)
}

/// The flag of a country, if it is one of those embedded.
pub(crate) fn get(country: Country) -> Option<&'static Flag> {
    static FLAGS: OnceLock<Vec<Flag>> = OnceLock::new();
    FLAGS.get_or_init(|| decode().unwrap_or_default()).iter().find(|f| f.country == country)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_are_read_with_their_colours() {
        let pixel = |code: &str, row: u32| {
            let flag = get(Country::from_code(code).unwrap()).unwrap();
            let at = ((flag.height * row / 4 * WIDTH + WIDTH / 2) * 4) as usize;
            <[u8; 3]>::try_from(&flag.bgra[at..at + 3]).unwrap()
        };
        assert_eq!(pixel("POL", 1), [255, 255, 255]);
        let [blue, _, red] = pixel("POL", 3);
        assert!(red > 200 && blue < 100);
        assert!(get(Country::KOREA).is_some() && Country::from_code("ZZZ").and_then(get).is_none());
    }
}
