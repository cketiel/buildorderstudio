//! Prints each player's gathered minerals and gas every 720 frames: "replay slot frame minerals gas".
//! Usage: income <file.rep>...
fn main() {
    for path in std::env::args().skip(1) {
        let name = std::path::Path::new(&path).file_name().unwrap().to_string_lossy().to_string();
        let data = std::fs::read(&path).unwrap();
        let Ok(s) = replay::container::read_sections(&data) else { continue };
        let Ok(h) = replay::header::parse_header(&s) else { continue };
        let mut g = engine::Game::new(&h, &s.map, s.unit_limit);
        let mut last = 0;
        for c in replay::commands::commands(&s.commands) {
            last = c.frame;
            g.feed(&c);
        }
        let mut f = 720;
        while f <= last.min(14400) {
            g.run_to(f);
            for p in &g.world.players {
                println!("{name} {} {f} {} {}", h.players[p.slot].slot_id, p.gathered.0, p.gathered.1);
            }
            f += 720;
        }
    }
}
