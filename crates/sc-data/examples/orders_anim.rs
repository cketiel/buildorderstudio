//! Lists every order of `orders.dat` with its name and the animation it plays.
//!
//! Usage: `cargo run -p sc-data --example orders_anim`

use std::error::Error;
use std::path::Path;

use sc_data::casc::{DEFAULT_INSTALLATION, Storage};
use sc_data::dat::{Dat, orders};
use sc_data::iscript::ANIMATIONS;

fn main() -> Result<(), Box<dyn Error>> {
    let storage = Storage::open(Path::new(DEFAULT_INSTALLATION))?;
    let table = Dat::new(storage.read("arr/orders.dat")?, orders::SIZE)?;
    let strings = sc_data::tbl::parse(&storage.read("rez/stat_txt.tbl")?)?;
    for id in 0..orders::ENTRIES {
        let label = table.value(orders::LABEL, id)? as usize;
        let name = if label == 0 { "-" } else { strings.get(label - 1).map_or("?", String::as_str) };
        let animation = table.value(orders::ANIMATION, id)? as usize;
        let animation_name = ANIMATIONS.get(animation).copied().unwrap_or("none");
        let (interruptable, queueable) = (table.value(orders::INTERRUPTABLE, id)?, table.value(orders::QUEUEABLE, id)?);
        println!("{id:3} {name:32} anim {animation:3} {animation_name:14} int {interruptable} queue {queueable}");
    }
    Ok(())
}
