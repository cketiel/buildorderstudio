//! Prints a replay's map: size, start locations, resources.
//!
//! Usage: `cargo run --release -p engine --example map -- <file.rep>`

use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args().nth(1).ok_or("missing replay path")?;
    let sections = replay::container::read_sections(&std::fs::read(&path)?)?;
    let map = engine::map::Map::parse(&sections.map);
    let starts: Vec<_> = map.starts.iter().map(|s| (s.slot, s.position.x, s.position.y)).collect();
    println!("{}x{} starts {starts:?}", map.width, map.height);
    for r in &map.resources {
        println!("{} {} {} {}", r.kind, r.position.x, r.position.y, r.amount);
    }
    Ok(())
}
