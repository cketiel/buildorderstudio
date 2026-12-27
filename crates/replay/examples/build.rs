//! Prints the build order of a replay as text.
//!
//! Usage: `cargo run --release -p replay --example build -- <file.rep> [--all]`
//!
//! With `--all`, cancelled, rejected and impossible events are listed too.

use std::error::Error;

use replay::build_order::{Status, frame_to_ms};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let path = args.next().ok_or("missing replay path")?;
    let all = args.any(|a| a == "--all");
    let bo = replay::parse(&std::fs::read(&path)?)?;
    println!("{}  ({} frames)", bo.header.map_name, bo.header.frames);
    for pb in &bo.players {
        println!("\n== {} [{}]", pb.player.name, pb.player.race.letter());
        for e in pb.events.iter().filter(|e| all || e.status == Status::Ok) {
            let s = frame_to_ms(e.frame) / 1000;
            let d = frame_to_ms(e.done_frame) / 1000;
            let level = if e.level > 0 { format!(" {}", e.level) } else { String::new() };
            let mark = if e.status == Status::Ok { String::new() } else { format!("  [{:?}]", e.status) };
            let click = if e.order_frame + 1 < e.frame {
                let c = frame_to_ms(e.order_frame) / 100;
                format!("  (click {}:{:02}.{})", c / 600, c / 10 % 60, c % 10)
            } else {
                String::new()
            };
            println!(
                "  {:>2}:{:02}  (done ~{:>2}:{:02})  {:>3}/{:<3} {}{level}{mark}{click}",
                s / 60,
                s % 60,
                d / 60,
                d % 60,
                e.supply(),
                e.supply_cap(),
                e.name()
            );
        }
    }
    Ok(())
}
