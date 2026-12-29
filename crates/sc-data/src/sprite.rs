//! The HD picture of a unit, a building or a resource, ready to be put on a map.

use std::cell::OnceCell;

use crate::anim::{Anim, DIFFUSE, TEAM_COLOR, TILE_UNITS};
use crate::bytes::{u16_at, u32_at};
use crate::casc::Storage;
use crate::dat::{self, Dat, flingy, sprites, units};
use crate::tileset::TILE_PIXELS;
use crate::{Error, Result};

/// Where the offsets of the sprites start in `sd/mainsd.anim`.
const SD_OFFSETS: usize = 332;
/// Most images that lead from one to another before one has graphics of its own.
const MAX_SHARED: usize = 4;
/// What the places of the frames are divided by to find them in the half-size textures.
const REDUCTION: u16 = 2;
const _: () = assert!(TILE_UNITS == TILE_PIXELS * REDUCTION as usize);

/// A picture and the place it takes around the middle of the unit.
#[derive(Debug, Clone, PartialEq)]
pub struct Sprite {
    /// Its width, in pixels ([`TILE_PIXELS`] a tile).
    pub width: usize,
    /// Its height, in pixels.
    pub height: usize,
    /// From the middle of the unit to the left edge, in pixels: negative to the left.
    pub left: f32,
    /// From the middle of the unit to the top edge, in pixels: negative upwards.
    pub top: f32,
    /// Red, green, blue, alpha and how much of the player's colour the pixel takes.
    pub pixels: Vec<[u8; 5]>,
}

/// Finds the sprites of an installation.
#[expect(missing_debug_implementations, reason = "the storage has millions of entries")]
pub struct SpriteReader<'s> {
    storage: &'s Storage,
    units: Dat,
    flingy: Dat,
    sprites: Dat,
    /// `sd/mainsd.anim`, which tells the images that share the graphics of another. Large: read if needed.
    shared: OnceCell<Vec<u8>>,
}

impl<'s> SpriteReader<'s> {
    /// Reads the tables that lead from a unit to its graphics.
    ///
    /// # Errors
    ///
    /// The errors of [`Storage::read`], and [`Error::Format`] if a table does not have its size.
    pub fn new(storage: &'s Storage) -> Result<Self> {
        Ok(SpriteReader {
            storage,
            units: Dat::new(storage.read("arr/units.dat")?, units::SIZE)?,
            flingy: Dat::new(storage.read("arr/flingy.dat")?, flingy::SIZE)?,
            sprites: Dat::new(storage.read("arr/sprites.dat")?, sprites::SIZE)?,
            shared: OnceCell::new(),
        })
    }

    /// The first frame of a unit (its `units.dat` number): a finished building, a full mineral field.
    ///
    /// # Errors
    ///
    /// The errors of [`Storage::read`], and [`Error::Format`] if the graphics are damaged.
    pub fn read(&self, unit: usize) -> Result<Sprite> {
        let mut image = dat::unit_image(&self.units, &self.flingy, &self.sprites, unit)?;
        for _ in 0..MAX_SHARED {
            match self.storage.read(&format!("hd2/anim/main_{image:03}.anim")) {
                Ok(file) => return Anim::new(file).as_ref().and_then(first_frame).ok_or(Error::Format("anim: first frame")),
                Err(Error::NotFound(path)) => image = self.shares_with(image)?.ok_or(Error::NotFound(path))?,
                Err(e) => return Err(e),
            }
        }
        Err(Error::Format("mainsd.anim: images that share each other's graphics"))
    }

    /// The image whose graphics an image uses, if it has none of its own.
    fn shares_with(&self, image: usize) -> Result<Option<usize>> {
        let file = if let Some(file) = self.shared.get() {
            file
        } else {
            let file = self.storage.read("sd/mainsd.anim")?;
            self.shared.get_or_init(|| file)
        };
        let Some(entry) = u32_at(file, SD_OFFSETS + image * 4).map(|offset| offset as usize) else { return Ok(None) };
        // No frames, and then the number of the other image.
        Ok(if u16_at(file, entry) == Some(0) { u16_at(file, entry + 2).map(usize::from) } else { None })
    }
}

/// The first frame of a half-size sprite.
fn first_frame(anim: &Anim) -> Option<Sprite> {
    let (frame, size) = (anim.frame(0)?, anim.sprite_size()?);
    let diffuse = anim.layer(DIFFUSE)?;
    let mask = anim.layer(TEAM_COLOR).filter(|m| (m.width, m.height) == (diffuse.width, diffuse.height));
    let reduced = |units: usize| units / usize::from(REDUCTION);
    let (x0, y0, width, height) = (reduced(frame.x), reduced(frame.y), reduced(frame.width), reduced(frame.height));
    if width == 0 || height == 0 || x0 + width > diffuse.width || y0 + height > diffuse.height {
        return None;
    }
    let mut pixels = Vec::with_capacity(width * height);
    for y in y0..y0 + height {
        for x in x0..x0 + width {
            let [red, green, blue, alpha] = diffuse.pixel(x, y);
            pixels.push([red, green, blue, alpha, mask.as_ref().map_or(0, |m| m.pixel(x, y)[0])]);
        }
    }
    let from_middle = |edge: i16, side: u16| (f32::from(edge) - f32::from(side) / 2.0) / f32::from(REDUCTION);
    Some(Sprite { width, height, left: from_middle(frame.left, size.width), top: from_middle(frame.top, size.height), pixels })
}
