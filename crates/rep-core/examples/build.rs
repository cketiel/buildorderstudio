//! Prints the build order of a replay as text.
//!
//! Usage: `cargo run --release -p rep-core --example build -- <file.rep> [--all]`
//!
//! With `--all`, cancelled, rejected and impossible events are listed too.

use rep_core::build_order::{Status, frame_to_ms};

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("missing replay path");
    let all = args.any(|a| a == "--all");
    let bo = rep_core::parse(&std::fs::read(&path).unwrap()).unwrap();
    println!("{}  ({} frames)", bo.header.map_name, bo.header.frames);
    for pb in &bo.players {
        println!("\n== {} [{}]", pb.player.name, pb.player.race.letter());
        for e in pb.events.iter().filter(|e| all || e.status == Status::Ok) {
            let s = frame_to_ms(e.frame) / 1000;
            let d = frame_to_ms(e.done_frame) / 1000;
            let level = if e.level > 0 { format!(" {}", e.level) } else { String::new() };
            let mut mark = if e.status == Status::Ok { String::new() } else { format!("  [{:?}]", e.status) };
            if e.order_frame + 1 < e.frame {
                let c = frame_to_ms(e.order_frame) / 100;
                mark += &format!("  (click {}:{:02}.{})", c / 600, c / 10 % 60, c % 10);
            }
            println!(
                "  {:>2}:{:02}  (done ~{:>2}:{:02})  {:>3}/{:<3} {}{}{}",
                s / 60,
                s % 60,
                d / 60,
                d % 60,
                e.supply(),
                e.supply_cap(),
                e.name(),
                level,
                mark
            );
        }
    }
}
