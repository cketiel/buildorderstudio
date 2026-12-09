//! Unit and building sprites from StarCraft: Remastered's HD graphics,
//! embedded in the executable (built by `sc-data`'s `sprite_png build`
//! example; see docs/ICONS.md).
//!
//! `sprites.bin`: the magic `BOSP`, the count (`u16`), then the unit id, width
//! and height of each sprite (`u16` each), then the deflated pixels: RGBA and
//! the team colour mask, five bytes a pixel, sprite after sprite.

use std::sync::OnceLock;

static FILE: &[u8] = include_bytes!("../../../assets/sprites/sprites.bin");

/// One sprite: straight RGBA and the team colour mask.
pub struct Sprite {
    pub id: u16,
    pub width: u32,
    pub height: u32,
    pixels: Vec<u8>,
}

fn all() -> &'static [Sprite] {
    static SPRITES: OnceLock<Vec<Sprite>> = OnceLock::new();
    SPRITES.get_or_init(|| decode().unwrap_or_default())
}

fn decode() -> Option<Vec<Sprite>> {
    if FILE.get(..4)? != b"BOSP" {
        return None;
    }
    let u16_at = |i: usize| Some(u16::from_le_bytes([*FILE.get(i)?, *FILE.get(i + 1)?]));
    let count = u16_at(4)? as usize;
    let data_at = 6 + count * 6;
    let pixels = miniz_oxide::inflate::decompress_to_vec(FILE.get(data_at..)?).ok()?;
    let mut out = Vec::with_capacity(count);
    let mut at = 0;
    for k in 0..count {
        let e = 6 + k * 6;
        let (id, width, height) = (u16_at(e)?, u16_at(e + 2)? as u32, u16_at(e + 4)? as u32);
        let n = (width * height * 5) as usize;
        out.push(Sprite { id, width, height, pixels: pixels.get(at..at + n)?.to_vec() });
        at += n;
    }
    Some(out)
}

/// The sprite of a unit or building, if there is one.
pub fn get(id: u16) -> Option<&'static Sprite> {
    all().iter().find(|s| s.id == id)
}

impl Sprite {
    /// Premultiplied BGRA, with the team colour parts tinted with a player's
    /// colour (`0xRRGGBB`), as the game does.
    pub fn bgra(&self, color: u32) -> Vec<u8> {
        let team = [(color >> 16) & 0xff, (color >> 8) & 0xff, color & 0xff];
        let mut out = Vec::with_capacity((self.width * self.height * 4) as usize);
        for px in self.pixels.as_chunks::<5>().0 {
            let (a, m) = (px[3] as u32, px[4] as u32);
            let mut c = [0u32; 3];
            for k in 0..3 {
                let v = px[k] as u32;
                let tinted = v * team[k] / 255;
                c[k] = (v * (255 - m) + tinted * m) / 255 * a / 255;
            }
            out.extend_from_slice(&[c[2] as u8, c[1] as u8, c[0] as u8, a as u8]);
        }
        out
    }
}
