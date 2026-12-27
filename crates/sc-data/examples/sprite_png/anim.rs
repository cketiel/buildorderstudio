//! The `.anim` files of the HD sprites: several textures (layers) that share the place of their frames.

use crate::bytes::{u16_at, u32_at};
use crate::dds;
use crate::image::Image;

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
pub(crate) const DIFFUSE: usize = 0;
/// Layer that tells how much of the player's colour each pixel takes.
pub(crate) const TEAM_COLOR: usize = 2;

/// An `.anim` file with one sprite.
pub(crate) struct Anim {
    file: Vec<u8>,
}

/// Where a frame is in the textures.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Frame {
    pub(crate) x: usize,
    pub(crate) y: usize,
    pub(crate) width: usize,
    pub(crate) height: usize,
}

impl Anim {
    /// `None` if the file is not an `.anim` with a sprite.
    pub(crate) fn new(file: Vec<u8>) -> Option<Self> {
        (file.starts_with(SIGNATURE) && file.len() >= TEXTURES + 3 * TEXTURE_SIZE).then_some(Anim { file })
    }

    pub(crate) fn frame_count(&self) -> usize {
        u16_at(&self.file, ENTRY).map_or(0, usize::from)
    }

    /// Names of the layers, in order.
    pub(crate) fn layer_names(&self) -> Vec<String> {
        let count = u16_at(&self.file, 8).map_or(0, usize::from);
        let names = self.file[LAYER_NAMES..ENTRY].as_chunks::<LAYER_NAME_SIZE>().0;
        names.iter().take(count).map(|name| String::from_utf8_lossy(name).trim_end_matches('\0').to_owned()).collect()
    }

    /// The DDS file of a layer, if the sprite has it.
    pub(crate) fn texture(&self, layer: usize) -> Option<&[u8]> {
        let at = TEXTURES + layer * TEXTURE_SIZE;
        let (offset, size) = (u32_at(&self.file, at)? as usize, u32_at(&self.file, at + 4)? as usize);
        if size < dds::HEADER_SIZE {
            return None;
        }
        self.file.get(offset..offset.checked_add(size)?)
    }

    pub(crate) fn layer(&self, layer: usize) -> Option<Image> {
        dds::decode(self.texture(layer)?)
    }

    pub(crate) fn frame(&self, frame: usize) -> Option<Frame> {
        let at = u32_at(&self.file, ENTRY + 8)? as usize + frame * FRAME_SIZE;
        let value = |offset: usize| u16_at(&self.file, at + offset).map(usize::from);
        Some(Frame { x: value(0)?, y: value(2)?, width: value(8)?, height: value(10)? })
    }
}

impl Frame {
    /// Whether the frame is not empty and is inside its texture.
    pub(crate) fn is_inside(self, texture: &Image) -> bool {
        self.width > 0 && self.x + self.width <= texture.width && self.y + self.height <= texture.height
    }
}
