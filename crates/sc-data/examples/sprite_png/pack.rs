//! Packs one frame of every unit and building, as the program embeds them.

use std::error::Error;

use replay::ids::UnitType;
use sc_data::anim::{Anim, DIFFUSE, Frame, TEAM_COLOR};
use sc_data::dds::Image;

use crate::bytes::{u16_at, u32_at};
use crate::sprites::GameSprites;

/// Where the offsets of the sprites start in `sd/mainsd.anim`.
const SD_OFFSETS: usize = 332;
/// Frame of the sprites that turn: facing down and to the right.
const TURNED_FRAME: usize = 12;

/// The packed sprites, and how they went.
#[derive(Debug, Default)]
pub(crate) struct Pack {
    entries: Vec<Entry>,
    /// Pixels of every sprite: RGBA and how much of the team colour each takes, five bytes a pixel.
    pixels: Vec<u8>,
    /// Units without a sprite that can be read.
    failed: Vec<&'static str>,
}

#[derive(Debug)]
struct Entry {
    unit: UnitType,
    width: u16,
    height: u16,
}

/// A frame scaled down, with the team colour as a fifth byte of each pixel.
struct Thumbnail {
    width: u16,
    height: u16,
    pixels: Vec<u8>,
}

impl Pack {
    /// Packs the sprites scaled to fit `size` pixels.
    pub(crate) fn build(game: &GameSprites, size: u16) -> Result<Pack, Box<dyn Error>> {
        let sd = game.storage.read("sd/mainsd.anim")?;
        let mut pack = Pack::default();
        for unit in replay::data::UNITS {
            let image = shared_image(game, &sd, game.image_of(unit.id)?);
            let thumbnail = game.read_anim(image).ok().flatten().and_then(|anim| thumbnail(&anim, size));
            if let Some(Thumbnail { width, height, pixels }) = thumbnail {
                pack.entries.push(Entry { unit: unit.id, width, height });
                pack.pixels.extend(pixels);
            } else {
                pack.failed.push(unit.name);
            }
        }
        Ok(pack)
    }

    /// The file: `BOSP`, the count, then the type, width and height of each sprite, and the deflated pixels.
    pub(crate) fn to_file(&self) -> Result<Vec<u8>, Box<dyn Error>> {
        let mut file = b"BOSP".to_vec();
        file.extend_from_slice(&u16::try_from(self.entries.len())?.to_le_bytes());
        for entry in &self.entries {
            for value in [entry.unit.raw(), entry.width, entry.height] {
                file.extend_from_slice(&value.to_le_bytes());
            }
        }
        file.extend(self.deflated());
        Ok(file)
    }

    fn deflated(&self) -> Vec<u8> {
        miniz_oxide::deflate::compress_to_vec(&self.pixels, 9)
    }

    pub(crate) fn print_summary(&self, size: u16) {
        println!(
            "{size} px: {} sprites, raw {} KB, deflated {} KB; failed {:?}",
            self.entries.len(),
            self.pixels.len() / 1024,
            self.deflated().len() / 1024,
            self.failed
        );
    }
}

/// The image whose graphics an image uses. The ones that share another's have no file of their own:
/// `sd/mainsd.anim` names it (no frames, then its number).
fn shared_image(game: &GameSprites, sd: &[u8], mut image: usize) -> usize {
    for _ in 0..4 {
        if game.storage.read(&GameSprites::path(image)).is_ok() {
            break;
        }
        let Some(entry) = u32_at(sd, SD_OFFSETS + image * 4).map(|offset| offset as usize) else { break };
        match (u16_at(sd, entry), u16_at(sd, entry + 2)) {
            (Some(0), Some(other)) => image = other.into(),
            _ => break,
        }
    }
    image
}

/// Whether the frame is not empty and is inside its texture.
pub(crate) fn is_inside(frame: Frame, texture: &Image) -> bool {
    frame.width > 0 && frame.x + frame.width <= texture.width && frame.y + frame.height <= texture.height
}

fn thumbnail(anim: &Anim, size: u16) -> Option<Thumbnail> {
    let frame = anim.frame(if anim.frame_count() > TURNED_FRAME { TURNED_FRAME } else { 0 })?;
    let diffuse = anim.layer(DIFFUSE)?;
    if !is_inside(frame, &diffuse) {
        return None;
    }
    // Some sprites (the Archons) have no team colour.
    let mask = anim.layer(TEAM_COLOR);
    let (frame_width, frame_height) = (u16::try_from(frame.width).ok()?, u16::try_from(frame.height).ok()?);
    let scale = (f32::from(frame_width.max(frame_height)) / f32::from(size)).max(1.0);
    let width = whole(f32::from(frame_width) / scale);
    let height = whole(f32::from(frame_height) / scale);
    let mut pixels = Vec::with_capacity(usize::from(width) * usize::from(height) * 5);
    for y in 0..height {
        for x in 0..width {
            let source_x = frame.x + usize::from(whole(f32::from(x) * scale));
            let source_y = frame.y + usize::from(whole(f32::from(y) * scale));
            pixels.extend(diffuse.pixel(source_x, source_y));
            pixels.push(mask.as_ref().map_or(0, |mask| mask.pixel(source_x, source_y)[0]));
        }
    }
    Some(Thumbnail { width, height, pixels })
}

#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "sizes of a sprite: positive and far below the limit")]
fn whole(value: f32) -> u16 {
    value as u16
}
