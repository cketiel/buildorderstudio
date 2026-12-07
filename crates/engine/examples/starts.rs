//! Prints every production or construction start: "replay player_id frame type model".
//! model is "engine" or "model" (the replay crate's estimate). Usage: starts <file.rep>...
use replay::build_order::{Item, Status};

fn main() {
    for path in std::env::args().skip(1) {
        let name = std::path::Path::new(&path).file_name().unwrap().to_string_lossy().to_string();
        let data = std::fs::read(&path).unwrap();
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
}
