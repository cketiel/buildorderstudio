//! Icon atlas embedded in the executable (built by `scripts/make-icons.ps1`).
//!
//! `atlas.bin` layout: the magic `BOIA`, width (`u16`), height (`u16`), then
//! two deflate-compressed planes of one byte per pixel: grey, then alpha.

use crate::icon_map;
use rep_core::build_order::Item;

static ATLAS: &[u8] = include_bytes!("../../assets/icons/atlas.bin");

/// Decoded atlas.
pub struct Atlas {
    pub width: u32,
    pub height: u32,
    /// Premultiplied BGRA pixels, ready for Direct2D.
    pub bgra: Vec<u8>,
}

/// Decompresses the atlas to premultiplied BGRA.
pub fn decode() -> Option<Atlas> {
    if ATLAS.get(..4)? != b"BOIA" {
        return None;
    }
    let width = u16::from_le_bytes([ATLAS[4], ATLAS[5]]) as u32;
    let height = u16::from_le_bytes([ATLAS[6], ATLAS[7]]) as u32;
    let planes = miniz_oxide::inflate::decompress_to_vec(&ATLAS[8..]).ok()?;
    let n = (width * height) as usize;
    if planes.len() != n * 2 {
        return None;
    }
    let (gray, alpha) = planes.split_at(n);
    let mut bgra = vec![0u8; n * 4];
    for (i, px) in bgra.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let a = alpha[i] as u16;
        let v = ((gray[i] as u16 * a + 127) / 255) as u8;
        px.copy_from_slice(&[v, v, v, a as u8]);
    }
    Some(Atlas { width, height, bgra })
}

/// Atlas slot of an item's icon.
pub fn slot(item: Item) -> Option<u32> {
    Some(match item {
        Item::Unit(id) | Item::Building(id) => icon_map::UNITS.iter().find(|(i, _)| *i == id)?.1,
        Item::Tech(id) => icon_map::TECHS.iter().find(|(i, _)| *i == id)?.1,
        Item::Upgrade(id) => icon_map::UPGRADES.iter().find(|(i, _)| *i == id)?.1,
    } as u32)
}

/// Rectangle of an item's icon inside the atlas, in pixels.
pub fn source_rect(item: Item) -> Option<(f32, f32, f32, f32)> {
    let slot = slot(item)?;
    let s = icon_map::ICON_SIZE;
    let x = (slot % icon_map::COLUMNS) * s;
    let y = (slot / icon_map::COLUMNS) * s;
    Some((x as f32, y as f32, (x + s) as f32, (y + s) as f32))
}
