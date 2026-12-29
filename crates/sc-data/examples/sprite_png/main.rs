//! Reads the HD sprites of the installation.
//!
//! Usage: `cargo run --release -p sc-data --example sprite_png -- <command>`
//!
//! - `<unit id> <frame> <player 0-7> <out.png>`: writes a frame with a player's colour.
//! - `build <out file> <size>`: packs one frame of every unit and building, scaled to fit `size` pixels,
//!   as the program embeds them.
//! - `measure <size>`: tells how much that pack takes.

use std::error::Error;

use replay::ids::UnitType;

mod bytes;
mod image;
mod pack;
mod sprites;

use pack::{Pack, is_inside};
use sc_data::anim::{DIFFUSE, TEAM_COLOR};
use sc_data::dds::{self, Image};
use sprites::GameSprites;

const USAGE: &str = "usage: sprite_png <unit id> <frame> <player 0-7> <out.png> | build <out file> <size> | measure <size>";

/// Colours of the players: the first pixels of `tminimap.pcx`.
const PLAYER_COLORS: [[u8; 3]; 8] =
    [[244, 4, 4], [12, 72, 204], [44, 180, 148], [136, 64, 156], [248, 140, 20], [112, 48, 20], [204, 224, 208], [252, 252, 56]];

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["measure", size] => {
            let size = size.parse()?;
            Pack::build(&GameSprites::open()?, size)?.print_summary(size);
        }
        ["build", path, size] => {
            let size = size.parse()?;
            let pack = Pack::build(&GameSprites::open()?, size)?;
            std::fs::write(path, pack.to_file()?)?;
            pack.print_summary(size);
        }
        [unit, frame, player, path] => {
            let color = PLAYER_COLORS.get(player.parse::<usize>()?).ok_or(USAGE)?;
            let image = render(UnitType::new(unit.parse()?), frame.parse()?, *color)?;
            std::fs::write(path, image::to_png(&image)?)?;
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

/// A frame of a unit with a player's colour.
fn render(unit: UnitType, frame_index: usize, team: [u8; 3]) -> Result<Image, Box<dyn Error>> {
    let game = GameSprites::open()?;
    let image = game.image_of(unit)?;
    let anim = game.read_anim(image)?.ok_or("the file has no sprite")?;
    let names = anim.layer_names();
    println!("unit {unit}: image {image}, {} frames, layers {names:?}", anim.frame_count());
    for (layer, name) in names.iter().enumerate() {
        if let Some(texture) = anim.layer(layer) {
            let format = anim.texture(layer).and_then(dds::format).map(String::from_utf8_lossy).unwrap_or_default();
            println!("  {name}: {}x{} {format}", texture.width, texture.height);
        }
    }
    let diffuse = anim.layer(DIFFUSE).ok_or("the sprite has no colours")?;
    let mask = anim.layer(TEAM_COLOR);
    let frame = anim.frame(frame_index).filter(|f| is_inside(*f, &diffuse)).ok_or("the sprite has no such frame")?;
    let mut out = Image::new(frame.width, frame.height);
    for y in 0..frame.height {
        for x in 0..frame.width {
            let mut color = diffuse.pixel(frame.x + x, frame.y + y);
            if let Some(mask) = &mask {
                let amount = mask.pixel(frame.x + x, frame.y + y)[0];
                for (channel, team) in color.iter_mut().zip(team) {
                    *channel = tint(*channel, team, amount);
                }
            }
            out.set_pixel(x, y, color);
        }
    }
    println!("frame {frame_index}: {}x{} at {},{}", frame.width, frame.height, frame.x, frame.y);
    Ok(out)
}

/// A channel multiplied by the team colour, as much as the mask says.
fn tint(channel: u8, team: u8, amount: u8) -> u8 {
    let (channel, team, amount) = (u32::from(channel), u32::from(team), u32::from(amount));
    let tinted = channel * team / 255;
    u8::try_from((channel * (255 - amount) + tinted * amount) / 255).unwrap_or(u8::MAX)
}
