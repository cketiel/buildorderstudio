//! Prints the fingerprint of maps: `cargo run -p maps --example fingerprint -- <file.rep|file.chk>...`.
//!
//! A replay gives the map it was played on; a `.chk` is a map's scenario file, taken out of its `.scx`
//! or `.scm` archive.

use maps::{MapId, Table};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    for path in std::env::args().skip(1) {
        let data = std::fs::read(&path)?;
        let chk = if path.to_ascii_lowercase().ends_with(".rep") { replay::container::read_sections(&data)?.map } else { data };
        let id = MapId::of_chk(&chk);
        let known = Table::builtin().map(id).map_or("not in the table", |m| m.title.as_str());
        println!("{id}\t{known}\t{path}");
    }
    Ok(())
}
