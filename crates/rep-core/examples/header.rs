//! Prints the header of one or more replays.
//!
//! Usage: `cargo run --release -p rep-core --example header -- <file.rep>...`

fn main() {
    for path in std::env::args().skip(1) {
        let data = std::fs::read(&path).unwrap();
        match rep_core::container::read_sections(&data).and_then(|s| rep_core::header::parse_header(&s)) {
            Ok(h) => {
                println!("{path}\n  map: {}  title: {}  host: {}  frames: {}", h.map_name, h.title, h.host, h.frames);
                for p in &h.players {
                    println!("    [{}] id={} slot={} type={} team={} {}", p.race.letter(), p.id, p.slot_id, p.kind, p.team, p.name);
                }
            }
            Err(e) => println!("{path}: error {e:?}"),
        }
    }
}
