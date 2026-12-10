//! Moves the steps that break a game rule to the first frame the rules
//! allow, pushing what depends on them.
//! Usage: fix_rules <file.bo> [variation id...]
//! Without variation ids it fixes the whole file: the main line, the
//! opponent and every variation (parents before their variations).
use buildorder::bo::{clock, item_name, BoFile};
use replay::build_order::Item;

type Moves = Vec<(Item, u8, u32, u32)>;

fn show(label: &str, list: &Moves) {
    for &(item, level, old, new) in list {
        println!("  {label:12} {:24} {} ({old}) -> {} ({new})  +{}", item_name(item, level), clock(old), clock(new), new - old);
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("file.bo");
    let text = std::fs::read_to_string(&path).expect("read");
    let mut bo = BoFile::parse(&text).expect("parse");
    let mut ids: Vec<String> = args.collect();
    let mut total = 0;
    if ids.is_empty() {
        let main = bo.fix_rules(0);
        show("main", &main);
        total += main.len();
        if let Some(o) = &mut bo.opponent {
            let theirs = o.fix_rules(0);
            show("opponent", &theirs);
            total += theirs.len();
        }
        ids = bo.variations.iter().map(|v| v.id.clone()).collect();
        ids.sort_by_key(|id| id.matches('.').count());
    }
    for id in ids {
        let Some((own, theirs)) = bo.fix_variation_rules(&id) else {
            println!("  variation {id}: could not be fixed");
            continue;
        };
        show(&format!("var {id}"), &own);
        show(&format!("var {id} opp"), &theirs);
        total += own.len() + theirs.len();
    }
    if total > 0 {
        std::fs::write(&path, bo.to_text()).expect("write");
    }
    println!("{total} moves");
}
