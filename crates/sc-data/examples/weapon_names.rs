//! For each worker, prints its ground weapon and the weapon its work loop fires, with names and cooldowns.
use sc_data::dat::{Column, Dat};
const W_LABEL: Column = Column { offset: 0, size: 2, first: 0, count: 130 };
const W_DAMAGE: Column = Column { offset: 3640, size: 2, first: 0, count: 130 };
const W_COOLDOWN: Column = Column { offset: 4160, size: 1, first: 0, count: 130 };
const U_GROUND: Column = Column { offset: 5892, size: 1, first: 0, count: 228 };
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let s = sc_data::casc::Storage::open(std::path::Path::new(r"C:\Program Files (x86)\StarCraft"))?;
    let w = Dat::new(s.read("arr/weapons.dat")?, 5460)?;
    let u = Dat::new(s.read("arr/units.dat")?, 19876)?;
    let tbl = sc_data::tbl::parse(&s.read("rez/stat_txt.tbl")?)?;
    let name = |i: usize| tbl.get((w.get(W_LABEL, i).unwrap() as usize).wrapping_sub(1)).cloned().unwrap_or_default();
    let show = |i: usize| format!("{i} {} (damage {}, cooldown {})", name(i), w.get(W_DAMAGE, i).unwrap(), w.get(W_COOLDOWN, i).unwrap());
    // Work loop weapons measured in iscript.bin: SCV useweapon 14, Probe useweapon 63; the Drone loop fires none.
    for (unit, label, work) in [(7usize, "SCV", Some(14usize)), (41, "Drone", None), (64, "Probe", Some(63))] {
        let g = u.get(U_GROUND, unit).unwrap() as usize;
        println!("{label}: ground weapon {}; work loop weapon {}", show(g), work.map(show).unwrap_or("none".into()));
    }
    Ok(())
}
