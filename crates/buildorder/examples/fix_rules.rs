//! Moves the steps that break a game rule to the first frame the rules
//! allow, pushing what depends on them.
//!
//! Without variation ids it fixes the whole file: the main line, the
//! opponent and every variation (parents before their variations).
//!
//! Usage: `cargo run -p buildorder --example fix_rules -- <file.bo> [variation id...]`

use std::error::Error;

use buildorder::bo::{BoFile, StepMove, clock, item_name};

fn show(label: &str, moves: &[StepMove]) {
    for m in moves {
        let (from, to) = (clock(m.from), clock(m.to));
        println!("  {label:12} {:24} {from} ({}) -> {to} ({})  +{}", item_name(m.item, m.level), m.from, m.to, m.delay());
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let path = args.next().ok_or("usage: fix_rules <file.bo> [variation id...]")?;
    let mut bo = BoFile::parse(&std::fs::read_to_string(&path)?)?;
    let mut ids: Vec<String> = args.collect();
    let mut total = 0;
    if ids.is_empty() {
        let main = bo.fix_rules(0);
        show("main", &main);
        total += main.len();
        if let Some(opponent) = &mut bo.opponent {
            let moves = opponent.fix_rules(0);
            show("opponent", &moves);
            total += moves.len();
        }
        ids = bo.variations.iter().map(|v| v.id.clone()).collect();
        ids.sort_by_key(|id| id.matches('.').count());
    }
    for id in ids {
        let Some(moves) = bo.fix_variation_rules(&id) else {
            println!("  variation {id}: could not be fixed");
            continue;
        };
        show(&format!("var {id}"), &moves.own);
        show(&format!("var {id} opp"), &moves.opponent);
        total += moves.own.len() + moves.opponent.len();
    }
    if total > 0 {
        std::fs::write(&path, bo.to_text())?;
    }
    println!("{total} moves");
    Ok(())
}
