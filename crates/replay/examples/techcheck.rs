//! Checks every replay given on the command line against the tech tree and
//! prints the orders that break it (to test the rules on real games).
//!
//! Usage: `cargo run --release -p replay --example techcheck -- <file.rep>...`

fn main() {
    let mut total = 0;
    let mut orders = 0;
    for path in std::env::args().skip(1) {
        let Ok(data) = std::fs::read(&path) else { continue };
        let Ok(bo) = replay::parse(&data) else { continue };
        for pb in &bo.players {
            orders += pb.events.len();
            for p in replay::tech::check(pb.player.race, &pb.events) {
                total += 1;
                let e = &pb.events[p.event];
                println!("{path} | {} | {} {:?} @{} -> {:?}", pb.player.name, e.name(), e.status, e.frame, p.missing);
            }
        }
    }
    println!("problems: {total} of {orders} orders");
}
