//! Opens a StarCraft: Remastered installation and lists the game's data files found in ROOT.
//!
//! Usage: `cargo run -p sc-data --example casc_probe -- [game folder] [filter]`

use std::error::Error;
use std::path::Path;
use std::time::Instant;

use sc_data::casc::{DEFAULT_INSTALLATION, Storage};

/// Files listed at most.
const SHOWN: usize = 60;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let root = args.next().unwrap_or_else(|| DEFAULT_INSTALLATION.into());
    let filter = args.next().unwrap_or_else(|| "arr/".into());
    let start = Instant::now();
    let storage = Storage::open(Path::new(&root))?;
    println!("version {} build {} opened in {:?}", storage.version, storage.build_key, start.elapsed());
    let mut paths: Vec<&str> = storage.paths().filter(|p| p.contains(&filter)).collect();
    paths.sort_unstable();
    for path in paths.iter().take(SHOWN) {
        match storage.read(path) {
            Ok(data) => println!("{:>8}  {path}", data.len()),
            Err(e) => println!("   ERROR  {path}: {e}"),
        }
    }
    println!("{} paths match", paths.len());
    Ok(())
}
