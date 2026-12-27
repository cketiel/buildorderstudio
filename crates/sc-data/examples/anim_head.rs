//! Prints the header of a unit's HD sprite.
//!
//! Usage: `cargo run -p sc-data --example anim_head -- <unit id>...`

use std::error::Error;
use std::path::Path;

use sc_data::casc::{DEFAULT_INSTALLATION, Storage};
use sc_data::dat::{self, Dat, flingy, sprites, units};

/// Where the entry of the sprite starts, after the header and the names of the layers.
const ENTRY: usize = 332;

/// `count` numbers of 16 bits from `offset`; 0 past the end of the file.
fn words(file: &[u8], offset: usize, count: usize) -> Vec<u16> {
    (0..count).map(|i| file.get(offset + i * 2..offset + i * 2 + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))).collect()
}

fn main() -> Result<(), Box<dyn Error>> {
    let storage = Storage::open(Path::new(DEFAULT_INSTALLATION))?;
    let units = Dat::new(storage.read("arr/units.dat")?, units::SIZE)?;
    let flingy = Dat::new(storage.read("arr/flingy.dat")?, flingy::SIZE)?;
    let sprites = Dat::new(storage.read("arr/sprites.dat")?, sprites::SIZE)?;
    for arg in std::env::args().skip(1) {
        let unit: usize = arg.parse()?;
        let image = dat::unit_image(&units, &flingy, &sprites, unit)?;
        let file = storage.read(&format!("anim/main_{image:03}.anim")).unwrap_or_default();
        println!("unit {unit} image {image} len {} head {:?} entry {:?}", file.len(), words(&file, 0, 6), words(&file, ENTRY, 12));
    }
    Ok(())
}
