//! Prints every production or construction start: "replay slot frame type model".
//! The model is "engine" or "model" (the replay crate's estimate).
//!
//! Usage: `cargo run --release -p engine --example starts -- <file.rep>...`

use std::error::Error;
use std::path::Path;

use replay::build_order::{Item, Status};

fn main() -> Result<(), Box<dyn Error>> {
    for path in std::env::args().skip(1) {
        let name = Path::new(&path).file_name().unwrap_or_default().to_string_lossy();
        let data = std::fs::read(&path)?;
        for (model, bo) in [("engine", engine::build_order::parse(&data)), ("model", replay::parse(&data))] {
            let Ok(bo) = bo else { continue };
            for pb in &bo.players {
                for e in &pb.events {
                    if e.status != Status::Ok && e.status != Status::Cancelled {
                        continue;
                    }
                    if let Item::Unit(t) | Item::Building(t) = e.item {
                        println!("{name} {} {} {t} {model}", pb.player.slot_id, e.frame);
                    }
                }
            }
        }
    }
    Ok(())
}
