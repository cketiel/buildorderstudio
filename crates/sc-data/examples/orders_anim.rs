//! Lists every order of `orders.dat` with its name and the animation it plays.

use sc_data::dat::{Column, Dat};
use sc_data::iscript::ANIMATIONS;

const LABEL: Column = Column { offset: 0, size: 2, first: 0, count: 189 };
const INTERRUPTABLE: Column = Column { offset: 1323, size: 1, first: 0, count: 189 };
const QUEUEABLE: Column = Column { offset: 1701, size: 1, first: 0, count: 189 };
const ANIMATION: Column = Column { offset: 3024, size: 1, first: 0, count: 189 };

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let s = sc_data::casc::Storage::open(std::path::Path::new(r"C:\Program Files (x86)\StarCraft"))?;
    let o = Dat::new(s.read("arr/orders.dat")?, 4158)?;
    let tbl = sc_data::tbl::parse(&s.read("rez/stat_txt.tbl")?)?;
    for i in 0..189 {
        let label = o.get(LABEL, i).unwrap() as usize;
        // Labels are 1-based string numbers; 0 means none.
        let name = if label == 0 { "-" } else { tbl.get(label - 1).map(String::as_str).unwrap_or("?") };
        let anim = o.get(ANIMATION, i).unwrap() as usize;
        let a = ANIMATIONS.get(anim).copied().unwrap_or("none");
        println!("{i:3} {name:32} anim {anim:3} {a:14} int {} queue {}", o.get(INTERRUPTABLE, i).unwrap(), o.get(QUEUEABLE, i).unwrap());
    }
    Ok(())
}
