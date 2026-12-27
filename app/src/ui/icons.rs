//! Icon atlas embedded in the executable (built by `scripts/make-icons.ps1`).
//!
//! `atlas.bin` layout: the magic `BOIA`, width (`u16`), height (`u16`), then
//! two deflate-compressed planes of one byte per pixel: grey, then alpha.

use replay::build_order::Item;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

use crate::platform::gfx::rect;
use crate::ui::icon_map;

static ATLAS: &[u8] = include_bytes!("../../../assets/icons/atlas.bin");

/// Decoded atlas.
pub(crate) struct Atlas {
    pub width: u32,
    pub height: u32,
    /// Premultiplied BGRA pixels, ready for Direct2D.
    pub bgra: Vec<u8>,
}

/// Decompresses the atlas to premultiplied BGRA.
pub(crate) fn decode() -> Option<Atlas> {
    if ATLAS.get(..4)? != b"BOIA" {
        return None;
    }
    let width = u32::from(u16::from_le_bytes([ATLAS[4], ATLAS[5]]));
    let height = u32::from(u16::from_le_bytes([ATLAS[6], ATLAS[7]]));
    let planes = miniz_oxide::inflate::decompress_to_vec(&ATLAS[8..]).ok()?;
    let n = (width * height) as usize;
    if planes.len() != n * 2 {
        return None;
    }
    let (gray, alpha) = planes.split_at(n);
    let mut bgra = vec![0u8; n * 4];
    for (i, px) in bgra.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let a = u16::from(alpha[i]);
        let v = ((u16::from(gray[i]) * a + 127) / 255) as u8;
        px.copy_from_slice(&[v, v, v, a as u8]);
    }
    Some(Atlas { width, height, bgra })
}

/// Atlas slot of an item's icon.
pub(crate) fn slot(item: Item) -> Option<u32> {
    Some(u32::from(match item {
        Item::Unit(id) | Item::Building(id) => icon_map::UNITS.iter().find(|(i, _)| *i == id.raw())?.1,
        Item::Tech(id) => icon_map::TECHS.iter().find(|(i, _)| *i == id.raw())?.1,
        Item::Upgrade(id) => icon_map::UPGRADES.iter().find(|(i, _)| *i == id.raw())?.1,
        Item::Scout => return None,
    }))
}

/// Rectangle of an item's icon inside the atlas, in pixels.
pub(crate) fn source_rect(item: Item) -> Option<D2D_RECT_F> {
    let slot = slot(item)?;
    let s = icon_map::ICON_SIZE;
    let x = (slot % icon_map::COLUMNS) * s;
    let y = (slot / icon_map::COLUMNS) * s;
    Some(rect(x as f32, y as f32, (x + s) as f32, (y + s) as f32))
}

/// An item's icon as a PNG file (grey and alpha), for pages outside the
/// window such as the print view.
pub(crate) fn png(item: Item) -> Option<Vec<u8>> {
    let width = u16::from_le_bytes([*ATLAS.get(4)?, *ATLAS.get(5)?]) as usize;
    let planes = miniz_oxide::inflate::decompress_to_vec(ATLAS.get(8..)?).ok()?;
    let n = planes.len() / 2;
    let (gray, alpha) = planes.split_at(n);
    let src = source_rect(item)?;
    let (x0, y0) = (src.left, src.top);
    let s = icon_map::ICON_SIZE as usize;
    // Rows of the image, each with filter byte 0, then grey and alpha.
    let mut raw = Vec::with_capacity(s * (s * 2 + 1));
    for y in 0..s {
        raw.push(0);
        for x in 0..s {
            let i = (y0 as usize + y) * width + x0 as usize + x;
            raw.extend_from_slice(&[*gray.get(i)?, *alpha.get(i)?]);
        }
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&support::zip::crc32(&body).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(s as u32).to_be_bytes());
    ihdr.extend_from_slice(&(s as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 4, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 9));
    chunk(b"IEND", &[]);
    Some(out)
}
