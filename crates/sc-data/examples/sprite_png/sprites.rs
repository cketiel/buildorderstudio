//! Finds the HD sprite of a unit in the installation.

use std::path::Path;

use replay::ids::UnitType;
use sc_data::Result;
use sc_data::anim::Anim;
use sc_data::casc::{DEFAULT_INSTALLATION, Storage};
use sc_data::dat::{self, Dat, flingy, sprites, units};

/// The game's files that lead from a unit to its sprite.
pub(crate) struct GameSprites {
    pub(crate) storage: Storage,
    units: Dat,
    flingy: Dat,
    sprites: Dat,
}

impl GameSprites {
    pub(crate) fn open() -> Result<Self> {
        let storage = Storage::open(Path::new(DEFAULT_INSTALLATION))?;
        let units = Dat::new(storage.read("arr/units.dat")?, units::SIZE)?;
        let flingy = Dat::new(storage.read("arr/flingy.dat")?, flingy::SIZE)?;
        let sprites = Dat::new(storage.read("arr/sprites.dat")?, sprites::SIZE)?;
        Ok(GameSprites { storage, units, flingy, sprites })
    }

    pub(crate) fn image_of(&self, unit: UnitType) -> Result<usize> {
        dat::unit_image(&self.units, &self.flingy, &self.sprites, unit.index())
    }

    /// Path of the HD graphics of an image.
    pub(crate) fn path(image: usize) -> String {
        format!("anim/main_{image:03}.anim")
    }

    /// The graphics of an image; `None` if the file has no sprite.
    pub(crate) fn read_anim(&self, image: usize) -> Result<Option<Anim>> {
        Ok(Anim::new(self.storage.read(&Self::path(image))?))
    }
}
