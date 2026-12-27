//! Prints each building's placement size, in tiles, from `units.dat`.
//!
//! Usage: `cargo run -p sc-data --example placement`

use std::error::Error;
use std::path::Path;

use sc_data::casc::{DEFAULT_INSTALLATION, Storage};
use sc_data::dat::{Dat, units};

/// Pixels per side of a map tile.
const TILE_SIZE: u32 = 32;

fn main() -> Result<(), Box<dyn Error>> {
    let storage = Storage::open(Path::new(DEFAULT_INSTALLATION))?;
    let units = Dat::new(storage.read("arr/units.dat")?, units::SIZE)?;
    // The entries of the buildings a player can have.
    for id in 106..=175 {
        let size = units.value(units::PLACEMENT_BOX, id)?;
        println!("        {id} => ({}, {}),", (size & 0xFFFF) / TILE_SIZE, (size >> 16) / TILE_SIZE);
    }
    Ok(())
}
