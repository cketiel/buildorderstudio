//! Prints what a replay shows on its map: `cargo run -p maps --example game -- <file.rep>...`.
//!
//! For each player: its base, the fastest order to look for the enemy and how its first scout did. Replays
//! on maps the table does not know are skipped.

use maps::{Game, Table};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let table = Table::builtin();
    for path in std::env::args().skip(1) {
        let data = std::fs::read(&path)?;
        let Some(game) = Game::from_replay(&data, table)? else { continue };
        println!("{path}\n  {}", game.map().title);
        let bases: Vec<Option<u8>> = game.sides().iter().map(|s| s.base).collect();
        for side in game.sides() {
            let Some(base) = side.base else { continue };
            let clock = game.base(base).map_or(0, |b| b.clock);
            let worker = replay::data::worker(side.race);
            print!("  slot {} {:?} at {clock}:", side.slot_index, side.race);
            if let Some(search) = game.search(base, worker) {
                let order: Vec<String> = search.sightings.iter().map(|s| format!("{}@{}", s.base, s.frames)).collect();
                print!(" search {} average {}", order.join(" "), search.average);
            }
            let enemy = bases.iter().flatten().copied().find(|&b| b != base);
            if let Some(review) = enemy.and_then(|e| game.review(side, e)) {
                print!(" | scout left {} visits {:?} seen {:?} straight {:?}", review.left, review.visits, review.seen, review.straight);
            }
            println!();
        }
    }
    Ok(())
}
