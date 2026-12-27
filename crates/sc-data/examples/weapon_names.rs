//! For each worker, prints its ground weapon and the weapon its work loop fires, with names and cooldowns.
//!
//! Usage: `cargo run -p sc-data --example weapon_names`

use std::error::Error;
use std::path::Path;

use sc_data::casc::{DEFAULT_INSTALLATION, Storage};
use sc_data::dat::{Dat, units, weapons};

/// A worker and the weapon its work loop fires, measured in `iscript.bin`; the Drone's fires none.
struct Worker {
    name: &'static str,
    unit: usize,
    work_weapon: Option<usize>,
}

const WORKERS: [Worker; 3] = [
    Worker { name: "SCV", unit: 7, work_weapon: Some(14) },
    Worker { name: "Drone", unit: 41, work_weapon: None },
    Worker { name: "Probe", unit: 64, work_weapon: Some(63) },
];

fn main() -> Result<(), Box<dyn Error>> {
    let storage = Storage::open(Path::new(DEFAULT_INSTALLATION))?;
    let weapons = Dat::new(storage.read("arr/weapons.dat")?, weapons::SIZE)?;
    let units = Dat::new(storage.read("arr/units.dat")?, units::SIZE)?;
    let strings = sc_data::tbl::parse(&storage.read("rez/stat_txt.tbl")?)?;
    let describe = |weapon: usize| -> sc_data::Result<String> {
        let label = weapons.value(weapons::LABEL, weapon)? as usize;
        let name = label.checked_sub(1).and_then(|i| strings.get(i)).map_or("", String::as_str);
        let (damage, cooldown) = (weapons.value(weapons::DAMAGE, weapon)?, weapons.value(weapons::COOLDOWN, weapon)?);
        Ok(format!("{weapon} {name} (damage {damage}, cooldown {cooldown})"))
    };
    for worker in WORKERS {
        let ground = describe(units.value(units::GROUND_WEAPON, worker.unit)? as usize)?;
        let work = worker.work_weapon.map_or(Ok("none".into()), describe)?;
        println!("{}: ground weapon {ground}; work loop weapon {work}", worker.name);
    }
    Ok(())
}
