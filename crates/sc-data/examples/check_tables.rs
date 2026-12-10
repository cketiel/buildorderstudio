//! Compares the hand-written tables of `replay::data` with the installation's DAT files
//! (PRD-CST-005, inference I7). Prints every difference.

use replay::data;
use sc_data::dat::{Dat, techdata, units, upgrades};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::args().nth(1).unwrap_or(r"C:\Program Files (x86)\StarCraft".into());
    let s = sc_data::casc::Storage::open(std::path::Path::new(&root))?;
    println!("StarCraft {}", s.version);
    let u = Dat::new(s.read("arr/units.dat")?, units::SIZE)?;
    let g = Dat::new(s.read("arr/upgrades.dat")?, upgrades::SIZE)?;
    let t = Dat::new(s.read("arr/techdata.dat")?, techdata::SIZE)?;
    let mut diffs = 0;
    let mut check = |what: String, ours: u32, game: u32| {
        if ours != game {
            diffs += 1;
            println!("DIFF {what}: data.rs {ours}, game {game}");
        }
    };
    for d in data::UNITS {
        let id = d.id as usize;
        let n = format!("unit {} {}", d.id, d.name);
        check(format!("{n} minerals"), d.minerals as u32, u.get(units::MINERAL_COST, id).unwrap());
        check(format!("{n} gas"), d.gas as u32, u.get(units::VESPENE_COST, id).unwrap());
        check(format!("{n} time"), d.time as u32, u.get(units::BUILD_TIME, id).unwrap());
        // data.rs counts the supply of one order: a Zergling or Scourge order makes two units.
        let pair = if matches!(d.id, 37 | 47) { 2 } else { 1 };
        check(format!("{n} supply x2 (per order)"), d.supply_x2 as u32, pair * u.get(units::SUPPLY_REQUIRED, id).unwrap());
        // Lair and Hive provide the Hatchery's supply in the game; data.rs counts it once, on the
        // Hatchery they morph from, so a morph does not add it again.
        if !matches!(d.id, 132 | 133) {
            check(format!("{n} provides x2"), d.provides_x2 as u32, u.get(units::SUPPLY_PROVIDED, id).unwrap());
        }
    }
    for d in data::TECHS {
        let id = d.id as usize;
        let n = format!("tech {} {}", d.id, d.name);
        check(format!("{n} minerals"), d.cost as u32, t.get(techdata::MINERAL_COST, id).unwrap());
        check(format!("{n} gas"), d.cost as u32, t.get(techdata::VESPENE_COST, id).unwrap());
        check(format!("{n} time"), d.time as u32, t.get(techdata::RESEARCH_TIME, id).unwrap());
    }
    for d in data::UPGRADES {
        let id = d.id as usize;
        let n = format!("upgrade {} {}", d.id, d.name);
        let levels = g.get(upgrades::MAX_REPEATS, id).unwrap() as u8;
        for lv in 1..=levels {
            let k = lv as u32 - 1;
            let gm = g.get(upgrades::MINERAL_COST_BASE, id).unwrap() + k * g.get(upgrades::MINERAL_COST_FACTOR, id).unwrap();
            let gg = g.get(upgrades::VESPENE_COST_BASE, id).unwrap() + k * g.get(upgrades::VESPENE_COST_FACTOR, id).unwrap();
            let gt = g.get(upgrades::RESEARCH_TIME_BASE, id).unwrap() + k * g.get(upgrades::RESEARCH_TIME_FACTOR, id).unwrap();
            check(format!("{n} L{lv} minerals"), d.cost_at(lv) as u32, gm);
            check(format!("{n} L{lv} gas"), d.cost_at(lv) as u32, gg);
            check(format!("{n} L{lv} time"), d.time_at(lv) as u32, gt);
        }
    }
    println!("{} units, {} techs, {} upgrades checked; {diffs} differences", data::UNITS.len(), data::TECHS.len(), data::UPGRADES.len());
    Ok(())
}
