//! Decodes the DDS textures of the sprites (DXT1 and DXT5).

use crate::bytes::{u16_at, u32_at};
use crate::image::Image;

/// First bytes of a DDS file.
pub(crate) const SIGNATURE: &[u8] = b"DDS ";
/// Bytes before the pixels.
pub(crate) const HEADER_SIZE: usize = 128;

type Rgb = [u8; 3];

/// Decodes a texture. `None` if it is not a DDS or it ends too soon.
pub(crate) fn decode(file: &[u8]) -> Option<Image> {
    if !file.starts_with(SIGNATURE) {
        return None;
    }
    let mut image = Image::new(u32_at(file, 16)? as usize, u32_at(file, 12)? as usize);
    let has_alpha = format(file)? != b"DXT1";
    let block_size = if has_alpha { 16 } else { 8 };
    let blocks = file.get(HEADER_SIZE..)?.chunks_exact(block_size);
    let columns = image.width.div_ceil(4);
    if blocks.len() < columns * image.height.div_ceil(4) {
        return None;
    }
    for (i, block) in blocks.take(columns * image.height.div_ceil(4)).enumerate() {
        let (left, top) = (i % columns * 4, i / columns * 4);
        for (k, color) in decode_block(block, has_alpha)?.into_iter().enumerate() {
            let (x, y) = (left + k % 4, top + k / 4);
            if x < image.width && y < image.height {
                image.set_pixel(x, y, color);
            }
        }
    }
    Some(image)
}

/// The four letters that name the compression.
pub(crate) fn format(file: &[u8]) -> Option<&[u8]> {
    file.get(84..88)
}

/// The sixteen pixels of a block. With alpha, its eight bytes come before the colours.
fn decode_block(block: &[u8], has_alpha: bool) -> Option<[[u8; 4]; 16]> {
    let (alpha, color) = if has_alpha { block.split_at(8) } else { block.split_at(0) };
    let palette = color_palette(u16_at(color, 0)?, u16_at(color, 2)?, has_alpha);
    let indices = u32_at(color, 4)?;
    let mut pixels: [[u8; 4]; 16] = std::array::from_fn(|k| palette[((indices >> (k * 2)) & 3) as usize]);
    if let [first, last, indices @ ..] = alpha {
        let levels = alpha_levels(*first, *last);
        let indices = indices.iter().rev().fold(0u64, |bits, &byte| (bits << 8) | u64::from(byte));
        for (k, pixel) in pixels.iter_mut().enumerate() {
            pixel[3] = levels[((indices >> (k * 3)) & 7) as usize];
        }
    }
    Some(pixels)
}

/// The four colours of a block: its two, and two between them. A block without alpha whose first colour is
/// not the larger has one between them, and transparent.
fn color_palette(first: u16, last: u16, has_alpha: bool) -> [[u8; 4]; 4] {
    let opaque = |[r, g, b]: Rgb| [r, g, b, u8::MAX];
    let (a, b) = (rgb565(first), rgb565(last));
    if has_alpha || first > last {
        [opaque(a), opaque(b), opaque(mix(a, b, 2, 1)), opaque(mix(a, b, 1, 2))]
    } else {
        [opaque(a), opaque(b), opaque(mix(a, b, 1, 1)), [0; 4]]
    }
}

/// The eight alpha levels of a block.
fn alpha_levels(first: u8, last: u8) -> [u8; 8] {
    let between = |i: u32, steps: u32| weighted(first, last, steps - i, i);
    if first > last {
        [first, last, between(1, 7), between(2, 7), between(3, 7), between(4, 7), between(5, 7), between(6, 7)]
    } else {
        [first, last, between(1, 5), between(2, 5), between(3, 5), between(4, 5), 0, u8::MAX]
    }
}

fn mix(a: Rgb, b: Rgb, weight_a: u32, weight_b: u32) -> Rgb {
    std::array::from_fn(|i| weighted(a[i], b[i], weight_a, weight_b))
}

/// Average of two values by weight, rounded down.
fn weighted(a: u8, b: u8, weight_a: u32, weight_b: u32) -> u8 {
    let sum = u32::from(a) * weight_a + u32::from(b) * weight_b;
    u8::try_from(sum / (weight_a + weight_b)).unwrap_or(u8::MAX)
}

fn rgb565(color: u16) -> Rgb {
    let channel = |shift: u16, max: u16| u8::try_from(u32::from((color >> shift) & max) * 255 / u32::from(max)).unwrap_or(u8::MAX);
    [channel(11, 31), channel(5, 63), channel(0, 31)]
}
