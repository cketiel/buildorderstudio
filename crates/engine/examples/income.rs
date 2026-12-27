//! Prints each player's gathered minerals and gas every 720 frames: "replay slot frame minerals gas".
//!
//! Usage: `cargo run --release -p engine --example income -- <file.rep>...`

use std::error::Error;
use std::path::Path;

/// Frames between two lines.
const INTERVAL: u32 = 720;
/// Last frame printed: about ten minutes.
const LAST_FRAME: u32 = 14_400;

fn main() -> Result<(), Box<dyn Error>> {
    for path in std::env::args().skip(1) {
        let name = Path::new(&path).file_name().unwrap_or_default().to_string_lossy();
        let Ok(sections) = replay::container::read_sections(&std::fs::read(&path)?) else { continue };
        let Ok(header) = replay::header::parse_header(&sections) else { continue };
        let mut game = engine::Game::new(&header, &sections.map, sections.unit_limit);
        let mut last = 0;
        for command in replay::commands::commands(&sections.commands) {
            last = command.frame;
            game.feed(&command);
        }
        for frame in (INTERVAL..=last.min(LAST_FRAME)).step_by(INTERVAL as usize) {
            game.run_to(frame);
            for player in &game.world().players {
                let slot = header.players[player.header_index].slot_id;
                println!("{name} {slot} {frame} {} {}", player.gathered.minerals, player.gathered.gas);
            }
        }
    }
    Ok(())
}
