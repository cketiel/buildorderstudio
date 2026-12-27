//! Decodes every script of `iscript.bin` and `iscriptx.bin`, then prints the animations of the three
//! workers, marking with `!` the commands that draw random numbers.
//!
//! Usage: `cargo run -p sc-data --example iscript_workers`

use std::error::Error;
use std::path::Path;

use sc_data::casc::{DEFAULT_INSTALLATION, Storage};
use sc_data::dat::{self, Dat, flingy, images, sprites, units};
use sc_data::iscript::{ANIMATIONS, Command, IScript};

/// The commands that draw random numbers.
const RANDOM: [&str; 3] = ["waitrand", "randcondjmp", "turnrand"];

const WORKERS: [(usize, &str); 3] = [(7, "SCV"), (41, "Drone"), (64, "Probe")];

fn main() -> Result<(), Box<dyn Error>> {
    let storage = Storage::open(Path::new(DEFAULT_INSTALLATION))?;
    let units = Dat::new(storage.read("arr/units.dat")?, units::SIZE)?;
    let flingy = Dat::new(storage.read("arr/flingy.dat")?, flingy::SIZE)?;
    let sprites = Dat::new(storage.read("arr/sprites.dat")?, sprites::SIZE)?;
    let images = Dat::new(storage.read("arr/images.dat")?, images::SIZE)?;
    let files = [
        ("iscript.bin", IScript::parse(storage.read("scripts/iscript.bin")?)?),
        ("iscriptx.bin", IScript::parse_at(storage.read("scripts/iscriptx.bin")?, 0)?),
    ];
    for (name, file) in &files {
        check_every_script(name, file);
    }
    for (unit, label) in WORKERS {
        let image = dat::unit_image(&units, &flingy, &sprites, unit)?;
        let script = u16::try_from(images.value(images::ISCRIPT, image)?)?;
        println!("\n=== {label}: image {image}, iscript {script}");
        for (name, file) in &files {
            print_script(name, file, script)?;
        }
    }
    Ok(())
}

/// Follows the code of every animation and reports what cannot be decoded.
fn check_every_script(name: &str, file: &IScript) {
    let mut commands = 0;
    for (id, script) in &file.scripts {
        for (animation, &start) in ANIMATIONS.iter().zip(&script.animations) {
            match file.reachable(start) {
                Ok(code) => commands += code.len(),
                Err(e) => println!("{name}: script {id} {animation} at {start}: {e}"),
            }
        }
    }
    println!("{name}: {} scripts decoded, {commands} reachable commands (with repeats across animations)", file.scripts.len());
}

fn print_script(name: &str, file: &IScript, id: u16) -> Result<(), Box<dyn Error>> {
    let script = file.scripts.get(&id).ok_or("the script is missing")?;
    println!("--- {name} (type {})", script.kind);
    for (animation, &start) in ANIMATIONS.iter().zip(&script.animations) {
        if start != 0 {
            let code: Vec<String> = file.reachable(start)?.values().map(describe).collect();
            println!("{animation:>14}: {}", code.join(" "));
        }
    }
    Ok(())
}

fn describe(command: &Command) -> String {
    let mark = if RANDOM.contains(&command.name()) { "!" } else { "" };
    format!("{mark}{}@{}{:?}", command.name(), command.offset, command.args)
}
