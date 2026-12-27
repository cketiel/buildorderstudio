//! Prints the header of one or more replays.
//!
//! Usage: `cargo run --release -p replay --example header -- <file.rep>...`

use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    for path in std::env::args().skip(1) {
        let data = std::fs::read(&path)?;
        match replay::container::read_sections(&data).and_then(|s| replay::header::parse_header(&s)) {
            Ok(h) => {
                println!("{path}\n  map: {}  title: {}  host: {}  frames: {}", h.map_name, h.title, h.host, h.frames);
                for p in &h.players {
                    println!("    [{}] id={} slot={} type={} team={} {}", p.race.letter(), p.id, p.slot_id, p.kind, p.team, p.name);
                }
            }
            Err(e) => println!("{path}: error {e:?}"),
        }
    }
    Ok(())
}
