//! Writes `crates/replay/src/game_tables.rs`: every setting of `units.dat`, `weapons.dat`, `upgrades.dat` and
//! `techdata.dat` that a build order can use, read from the installation, with the unit names of
//! `stat_txt.tbl`. Run it again after a game patch.
//!
//! Usage: `cargo run --release -p sc-data --example extract_tables -- [game folder] [output]`

use std::error::Error;
use std::fmt::Write;
use std::path::Path;

use sc_data::casc::{DEFAULT_INSTALLATION, Storage};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let root = args.next().unwrap_or_else(|| DEFAULT_INSTALLATION.into());
    let out = args.next().unwrap_or_else(|| "crates/replay/src/game_tables.rs".into());
    let storage = Storage::open(Path::new(&root))?;
    let u = storage.read("arr/units.dat")?;
    let w = storage.read("arr/weapons.dat")?;
    let g = storage.read("arr/upgrades.dat")?;
    let techs = storage.read("arr/techdata.dat")?;
    let names = sc_data::tbl::parse(&storage.read("rez/stat_txt.tbl")?)?;
    // The value of a column that starts at `off` and has `size` bytes per entry.
    let rd = |b: &[u8], off: usize, size: usize, i: usize| {
        b[off + i * size..off + i * size + size].iter().rev().fold(0u32, |a, &x| (a << 8) | u32::from(x))
    };
    let mut o = String::new();
    writeln!(o, "//! The game's own data, read from StarCraft {} by `sc-data/examples/extract_tables.rs`.", storage.version)?;
    writeln!(o, "//! Generated: do not edit by hand. Offsets and meanings: `docs/engine/formats/dat.md`.")?;
    writeln!(o, "//!\n//! Times are in frames (42 ms at Fastest); hit points are whole points (the file keeps 1/256).\n")?;
    writeln!(o, "#![expect(clippy::unreadable_literal, reason = \"generated: the numbers are written as the game keeps them\")]\n")?;
    writeln!(o, "use super::game_types::{{TechStats, UnitFlags, UnitStats, UpgradeStats, WeaponStats}};")?;
    writeln!(o, "use super::ids::{{TechType, UnitType, UpgradeType}};\n")?;
    writeln!(o, "/// Every entry of `units.dat`, by unit ID.\npub static UNITS: [UnitStats; 228] = [")?;
    for id in 0..228 {
        let name = names.get(id).map_or(String::new(), |n| n.replace('\\', "\\\\").replace('"', "\\\""));
        writeln!(
            o,
            "    UnitStats {{ id: UnitType::new({id}), name: \"{name}\", hit_points: {}, shields: {}, has_shields: {}, armor: {}, armor_upgrade: {}, sight: {}, size: {}, flags: UnitFlags::from_bits(0x{:04x}_{:04x}), place: ({}, {}), extent: [{}, {}, {}, {}], minerals: {}, gas: {}, time: {}, supply_required_x2: {}, supply_provided_x2: {}, ground_weapon: {}, air_weapon: {}, ground_hits: {}, air_hits: {}, turret: UnitType::new({}), build_score: {}, destroy_score: {}, brood_war: {} }},",
            rd(&u, 3156, 4, id) / 256,
            rd(&u, 2700, 2, id),
            rd(&u, 2472, 1, id) != 0,
            rd(&u, 8856, 1, id),
            rd(&u, 8400, 1, id),
            rd(&u, 8172, 1, id),
            rd(&u, 8628, 1, id),
            rd(&u, 7032, 4, id) >> 16,
            rd(&u, 7032, 4, id) & 0xFFFF,
            rd(&u, 11284, 2, id * 2),
            rd(&u, 11284, 2, id * 2 + 1),
            rd(&u, 12580, 2, id * 4),
            rd(&u, 12580, 2, id * 4 + 1),
            rd(&u, 12580, 2, id * 4 + 2),
            rd(&u, 12580, 2, id * 4 + 3),
            rd(&u, 14860, 2, id),
            rd(&u, 15316, 2, id),
            rd(&u, 15772, 2, id),
            rd(&u, 17140, 1, id),
            rd(&u, 16912, 1, id),
            rd(&u, 5892, 1, id),
            rd(&u, 6348, 1, id),
            rd(&u, 6120, 1, id),
            rd(&u, 6576, 1, id),
            rd(&u, 228, 2, id),
            rd(&u, 17824, 2, id),
            rd(&u, 18280, 2, id),
            rd(&u, 19192, 1, id) != 0,
        )?;
    }
    writeln!(o, "];\n\n/// Every entry of `weapons.dat`, by weapon ID.\npub static WEAPONS: [WeaponStats; 130] = [")?;
    for id in 0..130 {
        writeln!(
            o,
            "    WeaponStats {{ damage: {}, bonus: {}, upgrade: UpgradeType::new({}), cooldown: {}, factor: {}, min_range: {}, max_range: {} }},",
            rd(&w, 3640, 2, id),
            rd(&w, 3900, 2, id),
            rd(&w, 2210, 1, id),
            rd(&w, 4160, 1, id),
            rd(&w, 4290, 1, id),
            rd(&w, 1170, 4, id),
            rd(&w, 1690, 4, id),
        )?;
    }
    writeln!(o, "];\n\n/// Every entry of `upgrades.dat`, by upgrade ID.\npub static UPGRADES: [UpgradeStats; 61] = [")?;
    for id in 0..61 {
        writeln!(
            o,
            "    UpgradeStats {{ id: UpgradeType::new({id}), minerals: ({}, {}), gas: ({}, {}), time: ({}, {}), race: {}, max_level: {}, brood_war: {} }},",
            rd(&g, 0, 2, id),
            rd(&g, 122, 2, id),
            rd(&g, 244, 2, id),
            rd(&g, 366, 2, id),
            rd(&g, 488, 2, id),
            rd(&g, 610, 2, id),
            rd(&g, 1098, 1, id),
            rd(&g, 1159, 1, id),
            rd(&g, 1220, 1, id) != 0,
        )?;
    }
    writeln!(o, "];\n\n/// Every entry of `techdata.dat`, by tech ID.\npub static TECHS: [TechStats; 44] = [")?;
    for id in 0..44 {
        writeln!(
            o,
            "    TechStats {{ id: TechType::new({id}), minerals: {}, gas: {}, time: {}, energy: {}, race: {}, brood_war: {} }},",
            rd(&techs, 0, 2, id),
            rd(&techs, 88, 2, id),
            rd(&techs, 176, 2, id),
            rd(&techs, 264, 2, id),
            rd(&techs, 704, 1, id),
            rd(&techs, 792, 1, id) != 0,
        )?;
    }
    writeln!(o, "];")?;
    std::fs::write(&out, o)?;
    println!("written {out}");
    Ok(())
}
