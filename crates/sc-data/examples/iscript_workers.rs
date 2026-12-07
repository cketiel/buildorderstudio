//! Decodes every script of `iscript.bin` and `iscriptx.bin`, then prints the animations of the three
//! workers, flagging the commands that draw random numbers (`waitrand`, `randcondjmp`, `turnrand`).

use sc_data::dat::{Column, Dat};
use sc_data::iscript::{ANIMATIONS, IScript};

const UNITS_GRAPHICS: Column = Column { offset: 0, size: 1, first: 0, count: 228 };
const FLINGY_SPRITE: Column = Column { offset: 0, size: 2, first: 0, count: 209 };
const SPRITES_IMAGE: Column = Column { offset: 0, size: 2, first: 0, count: 517 };
const IMAGES_ISCRIPT: Column = Column { offset: 9990, size: 4, first: 0, count: 999 };

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let s = sc_data::casc::Storage::open(std::path::Path::new(r"C:\Program Files (x86)\StarCraft"))?;
    let units = Dat::new(s.read("arr/units.dat")?, 19876)?;
    let flingy = Dat::new(s.read("arr/flingy.dat")?, 3135)?;
    let sprites = Dat::new(s.read("arr/sprites.dat")?, 3229)?;
    let images = Dat::new(s.read("arr/images.dat")?, 37962)?;
    let files = [
        ("iscript.bin", IScript::parse(s.read("scripts/iscript.bin")?)?),
        ("iscriptx.bin", IScript::parse_at(s.read("scripts/iscriptx.bin")?, 0)?),
    ];
    for (name, isc) in &files {
        let mut cmds = 0;
        for (id, sc) in &isc.scripts {
            for (i, &a) in sc.animations.iter().enumerate() {
                match isc.reachable(a) {
                    Ok(c) => cmds += c.len(),
                    Err(e) => println!("{name}: script {id} {} at {a}: {e}", ANIMATIONS[i]),
                }
            }
        }
        println!("{name}: {} scripts decoded, {cmds} reachable commands (with repeats across animations)", isc.scripts.len());
    }
    for (unit, label) in [(7usize, "SCV"), (41, "Drone"), (64, "Probe")] {
        let f = units.get(UNITS_GRAPHICS, unit).unwrap() as usize;
        let sp = flingy.get(FLINGY_SPRITE, f).unwrap() as usize;
        let im = sprites.get(SPRITES_IMAGE, sp).unwrap() as usize;
        let id = images.get(IMAGES_ISCRIPT, im).unwrap() as u16;
        println!("\n=== {label}: flingy {f}, sprite {sp}, image {im}, iscript {id}");
        for (name, isc) in &files {
            let sc = &isc.scripts[&id];
            println!("--- {name} (type {})", sc.kind);
            for (i, &a) in sc.animations.iter().enumerate() {
                if a == 0 {
                    continue;
                }
                let code = isc.reachable(a)?;
                let line: Vec<String> = code
                    .values()
                    .map(|c| {
                        let mark = if matches!(c.opcode, 6 | 30 | 34) { "!" } else { "" };
                        format!("{mark}{}@{}{:?}", c.name(), c.offset, c.args)
                    })
                    .collect();
                println!("{:>14}: {}", ANIMATIONS[i], line.join(" "));
            }
        }
    }
    Ok(())
}
