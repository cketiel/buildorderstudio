//! The `.anim` files of the HD sprites: several textures (layers) that share the place of their frames.

use crate::bytes::{u16_at, u32_at};
use crate::dds::{self, Image};

/// First bytes of the file.
const SIGNATURE: &[u8] = b"ANIM";
/// The names of the layers, after the header.
const LAYER_NAMES: usize = 12;
const LAYER_NAME_SIZE: usize = 32;
/// The entry of the sprite, after the ten names.
const ENTRY: usize = LAYER_NAMES + 10 * LAYER_NAME_SIZE;
/// The place and size of each texture, within the entry.
const TEXTURES: usize = ENTRY + 12;
const TEXTURE_SIZE: usize = 12;
/// Bytes of the place of a frame.
const FRAME_SIZE: usize = 16;

/// Layer with the colours.
pub const DIFFUSE: usize = 0;
/// Layer that tells how much of the player's colour each pixel takes.
pub const TEAM_COLOR: usize = 2;

/// Pixels of a map tile in the units the places and offsets of the frames are written in, whatever the size of
/// the textures.
pub const TILE_UNITS: usize = 128;

/// An `.anim` file with one sprite.
#[derive(Debug)]
pub struct Anim {
    file: Vec<u8>,
}

/// Where a frame is in the textures and in the sprite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame {
    /// Left edge in the textures.
    pub x: usize,
    /// Top edge in the textures.
    pub y: usize,
    /// Left edge in the sprite, from the sprite's own left edge.
    pub left: i16,
    /// Top edge in the sprite.
    pub top: i16,
    /// Its width.
    pub width: usize,
    /// Its height.
    pub height: usize,
}

/// The size of a sprite, whose middle is where the unit is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpriteSize {
    /// Its width.
    pub width: u16,
    /// Its height.
    pub height: u16,
}

impl Anim {
    /// `None` if the file is not an `.anim` with a sprite.
    pub fn new(file: Vec<u8>) -> Option<Self> {
        (file.starts_with(SIGNATURE) && file.len() >= TEXTURES + 3 * TEXTURE_SIZE).then_some(Anim { file })
    }

    /// How many frames the sprite has.
    pub fn frame_count(&self) -> usize {
        u16_at(&self.file, ENTRY).map_or(0, usize::from)
    }

    /// Names of the layers, in order.
    pub fn layer_names(&self) -> Vec<String> {
        let count = u16_at(&self.file, 8).map_or(0, usize::from);
        let names = self.file[LAYER_NAMES..ENTRY].as_chunks::<LAYER_NAME_SIZE>().0;
        names.iter().take(count).map(|name| String::from_utf8_lossy(name).trim_end_matches('\0').to_owned()).collect()
    }

    /// The DDS file of a layer, if the sprite has it.
    pub fn texture(&self, layer: usize) -> Option<&[u8]> {
        let at = TEXTURES + layer * TEXTURE_SIZE;
        let (offset, size) = (u32_at(&self.file, at)? as usize, u32_at(&self.file, at + 4)? as usize);
        if size < dds::HEADER_SIZE {
            return None;
        }
        self.file.get(offset..offset.checked_add(size)?)
    }

    /// Size of the sprite the frames are placed in.
    pub fn sprite_size(&self) -> Option<SpriteSize> {
        Some(SpriteSize { width: u16_at(&self.file, ENTRY + 4)?, height: u16_at(&self.file, ENTRY + 6)? })
    }

    /// The texture of a layer, decoded.
    pub fn layer(&self, layer: usize) -> Option<Image> {
        dds::decode(self.texture(layer)?)
    }

    /// The place of a frame.
    pub fn frame(&self, frame: usize) -> Option<Frame> {
        let at = u32_at(&self.file, ENTRY + 8)? as usize + frame * FRAME_SIZE;
        let value = |offset: usize| u16_at(&self.file, at + offset).map(usize::from);
        let signed = |offset: usize| u16_at(&self.file, at + offset).map(u16::cast_signed);
        Some(Frame { x: value(0)?, y: value(2)?, left: signed(4)?, top: signed(6)?, width: value(8)?, height: value(10)? })
    }
}
