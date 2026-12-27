//! Compares the hand-written tables of `replay::data` with the installation's DAT files
//! (PRD-CST-005, inference I7). Prints every difference.
//!
//! Usage: `cargo run -p sc-data --example check_tables -- [game folder]`

use std::error::Error;
use std::path::Path;

use replay::data;
use replay::ids::UnitType;
use sc_data::casc::{DEFAULT_INSTALLATION, Storage};
use sc_data::dat::{Dat, techdata, units, upgrades};

fn main() -> Result<(), Box<dyn Error>> {
    let root = std::env::args().nth(1).unwrap_or_else(|| DEFAULT_INSTALLATION.into());
    let storage = Storage::open(Path::new(&root))?;
    println!("StarCraft {}", storage.version);
    let units_dat = Dat::new(storage.read("arr/units.dat")?, units::SIZE)?;
    let upgrades_dat = Dat::new(storage.read("arr/upgrades.dat")?, upgrades::SIZE)?;
    let techs_dat = Dat::new(storage.read("arr/techdata.dat")?, techdata::SIZE)?;
    let mut diffs = 0;
    let mut check = |what: String, ours: u32, game: u32| {
        if ours != game {
            diffs += 1;
            println!("DIFF {what}: data.rs {ours}, game {game}");
        }
    };
    for d in data::UNITS {
        let id = d.id.index();
        let n = format!("unit {} {}", d.id, d.name);
        check(format!("{n} minerals"), u32::from(d.minerals), units_dat.value(units::MINERAL_COST, id)?);
        check(format!("{n} gas"), u32::from(d.gas), units_dat.value(units::VESPENE_COST, id)?);
        check(format!("{n} time"), u32::from(d.time), units_dat.value(units::BUILD_TIME, id)?);
        // data.rs counts the supply of one order: a Zergling or Scourge order makes two units.
        let pair = if matches!(d.id, UnitType::ZERGLING | UnitType::SCOURGE) { 2 } else { 1 };
        check(format!("{n} supply x2 (per order)"), u32::from(d.supply_x2), pair * units_dat.value(units::SUPPLY_REQUIRED, id)?);
        // Lair and Hive provide the Hatchery's supply in the game; data.rs counts it once, on the
        // Hatchery they morph from, so a morph does not add it again.
        if !matches!(d.id, UnitType::LAIR | UnitType::HIVE) {
            check(format!("{n} provides x2"), u32::from(d.provides_x2), units_dat.value(units::SUPPLY_PROVIDED, id)?);
        }
    }
    for d in data::TECHS {
        let id = d.id.index();
        let n = format!("tech {} {}", d.id, d.name);
        check(format!("{n} minerals"), u32::from(d.cost), techs_dat.value(techdata::MINERAL_COST, id)?);
        check(format!("{n} gas"), u32::from(d.cost), techs_dat.value(techdata::VESPENE_COST, id)?);
        check(format!("{n} time"), u32::from(d.time), techs_dat.value(techdata::RESEARCH_TIME, id)?);
    }
    for d in data::UPGRADES {
        let id = d.id.index();
        let n = format!("upgrade {} {}", d.id, d.name);
        let levels = u8::try_from(upgrades_dat.value(upgrades::MAX_REPEATS, id)?)?;
        for lv in 1..=levels {
            let k = u32::from(lv) - 1;
            let gm = upgrades_dat.value(upgrades::MINERAL_COST_BASE, id)? + k * upgrades_dat.value(upgrades::MINERAL_COST_FACTOR, id)?;
            let gg = upgrades_dat.value(upgrades::VESPENE_COST_BASE, id)? + k * upgrades_dat.value(upgrades::VESPENE_COST_FACTOR, id)?;
            let gt = upgrades_dat.value(upgrades::RESEARCH_TIME_BASE, id)? + k * upgrades_dat.value(upgrades::RESEARCH_TIME_FACTOR, id)?;
            check(format!("{n} L{lv} minerals"), u32::from(d.cost_at(lv)), gm);
            check(format!("{n} L{lv} gas"), u32::from(d.cost_at(lv)), gg);
            check(format!("{n} L{lv} time"), u32::from(d.time_at(lv)), gt);
        }
    }
    println!("{} units, {} techs, {} upgrades checked; {diffs} differences", data::UNITS.len(), data::TECHS.len(), data::UPGRADES.len());
    Ok(())
}
