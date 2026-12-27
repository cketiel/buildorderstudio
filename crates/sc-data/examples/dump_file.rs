//! Writes a file of the storage to disk, for inspection.
//!
//! Usage: `cargo run -p sc-data --example dump_file -- <path> <out>`

use std::error::Error;
use std::path::Path;

use sc_data::casc::{DEFAULT_INSTALLATION, Storage};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(path), Some(out)) = (args.next(), args.next()) else { return Err("usage: dump_file <path> <out>".into()) };
    let storage = Storage::open(Path::new(DEFAULT_INSTALLATION))?;
    std::fs::write(out, storage.read(&path)?)?;
    Ok(())
}
