//! The ground of the maps, from the HD graphics of a tileset.
//!
//! A map gives a number for each of its tiles. `cv5` turns it into a picture number and `dds.vr4` has the
//! pictures, one DXT1 texture each. The half-size graphics (`hd2`) are used: 64 pixels a tile, twice the
//! original game's, in files small enough to be read in a moment.

use crate::bytes::{u16_at, u32_at};
use crate::casc::Storage;
use crate::dds::{self, Image};
use crate::{Error, Result};

/// Side of a tile's picture, in pixels.
pub const TILE_PIXELS: usize = 64;

/// The tilesets, in the order of the `ERA ` section of a map.
const NAMES: [&str; 8] = ["badlands", "platform", "install", "ashworld", "jungle", "desert", "ice", "twilight"];

/// Tiles of a `cv5` group, bytes of the group and where its picture numbers start.
const GROUP_TILES: usize = 16;
const GROUP_SIZE: usize = 52;
const GROUP_PICTURES: usize = 20;

/// Bytes before the first texture of `dds.vr4`: its size, the number of textures and the version.
const FILE_HEADER: usize = 8;
/// Bytes before each texture: a zero, its width, its height and its size.
const TEXTURE_HEADER: usize = 12;

/// The ground of a tileset.
#[derive(Debug)]
pub struct Tileset {
    groups: Vec<u8>,
    textures: Vec<u8>,
    /// Bytes from a texture to the next one: all have the same size.
    stride: usize,
}

impl Tileset {
    /// Reads a tileset of the installation by its number in a map's `ERA ` section.
    ///
    /// # Errors
    ///
    /// The errors of [`Storage::read`], and [`Error::Format`] if the graphics are not the expected ones.
    pub fn read(storage: &Storage, era: usize) -> Result<Tileset> {
        let name = NAMES[era % NAMES.len()];
        Tileset::new(storage.read(&format!("tileset/{name}.cv5"))?, storage.read(&format!("hd2/tileset/{name}.dds.vr4"))?)
    }

    /// A tileset from its `cv5` and `dds.vr4` files.
    ///
    /// # Errors
    ///
    /// [`Error::Format`] if the textures do not have [`TILE_PIXELS`] a side or not all have the same size.
    pub fn new(groups: Vec<u8>, textures: Vec<u8>) -> Result<Tileset> {
        let count = u16_at(&textures, 4).ok_or(Error::Format("dds.vr4: header"))?;
        let size = u32_at(&textures, FILE_HEADER + 8).ok_or(Error::Format("dds.vr4: first texture"))? as usize;
        let side = u16_at(&textures, FILE_HEADER + 4).map(usize::from);
        if side != Some(TILE_PIXELS) {
            return Err(Error::Format("dds.vr4: size of the textures"));
        }
        let stride = size.checked_add(TEXTURE_HEADER).ok_or(Error::Format("dds.vr4: size of a texture"))?;
        if stride.checked_mul(count.into()).and_then(|n| n.checked_add(FILE_HEADER)) != Some(textures.len()) {
            return Err(Error::Format("dds.vr4: textures of several sizes"));
        }
        Ok(Tileset { groups, textures, stride })
    }

    /// The picture of a tile, by its number in a map; `None` if the tileset does not have it.
    pub fn picture(&self, tile: u16) -> Option<Image> {
        let tile = usize::from(tile);
        let entry = tile / GROUP_TILES * GROUP_SIZE + GROUP_PICTURES + tile % GROUP_TILES * 2;
        let number = usize::from(u16_at(&self.groups, entry)?);
        let start = FILE_HEADER + number * self.stride + TEXTURE_HEADER;
        let image = dds::decode(self.textures.get(start..start + self.stride - TEXTURE_HEADER)?)?;
        (image.width == TILE_PIXELS && image.height == TILE_PIXELS).then_some(image)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damaged_files_are_errors_not_panics() {
        assert!(Tileset::new(Vec::new(), Vec::new()).is_err());
        let mut file = vec![0; 20];
        (file[4], file[12], file[14]) = (1, 64, 64);
        assert!(Tileset::new(Vec::new(), file.clone()).is_ok_and(|t| t.picture(0).is_none()));
        file[16] = 9;
        assert!(Tileset::new(Vec::new(), file).is_err(), "the texture is cut short");
    }
}
