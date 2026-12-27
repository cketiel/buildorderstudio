//! Writes `crates/maps/data/tile_colors.bin`: the average colour of every map tile of the eight tilesets,
//! read from the installation, so the program can draw a minimap without it.
//!
//! The file, before deflating: for each tileset, in the order of the `ERA ` section, the number of tile groups
//! (`u16`, little-endian), then 16 tiles a group and 3 bytes a tile (red, green, blue).
//!
//! Usage: `cargo run --release -p sc-data --example tile_colors -- [game folder] [output]`

use std::error::Error;
use std::path::Path;

use sc_data::casc::{DEFAULT_INSTALLATION, Storage};

/// The tilesets, in the order of the `ERA ` section (FMT-CHK-012).
const TILESETS: [&str; 8] = ["badlands", "platform", "install", "ashworld", "jungle", "desert", "ice", "twilight"];

/// Bytes of a tile group in a `.cv5`, and where its 16 megatiles start (FMT-CV5-001, FMT-CV5-002).
const GROUP_SIZE: usize = 52;
const GROUP_TILES_AT: usize = 20;

/// Bytes of a megatile in a `.vx4ex`: 16 references of 4 bytes, the lowest bit a horizontal flip.
const MEGATILE_SIZE: usize = 64;
/// Bytes of a minitile in a `.vr4`: 8 × 8 palette indexes.
const MINITILE_SIZE: usize = 64;

/// Compression level of the file: the smallest.
const DEFLATE_LEVEL: u8 = 10;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let root = args.next().unwrap_or_else(|| DEFAULT_INSTALLATION.into());
    let out = args.next().unwrap_or_else(|| "crates/maps/data/tile_colors.bin".into());
    let storage = Storage::open(Path::new(&root))?;
    let mut colors = Vec::new();
    for name in TILESETS {
        let read = |extension: &str| storage.read(&format!("tileset/{name}.{extension}"));
        let (cv5, vx4, vr4, wpe) = (read("cv5")?, read("vx4ex")?, read("vr4")?, read("wpe")?);
        let megatiles: Vec<[u8; 3]> = vx4.as_chunks::<MEGATILE_SIZE>().0.iter().map(|m| average(m, &vr4, &wpe)).collect();
        let groups = cv5.as_chunks::<GROUP_SIZE>().0;
        colors.extend(u16::try_from(groups.len())?.to_le_bytes());
        for group in groups {
            for index in group[GROUP_TILES_AT..].as_chunks::<2>().0 {
                colors.extend(megatiles.get(usize::from(u16::from_le_bytes(*index))).copied().unwrap_or_default());
            }
        }
        println!("{name}: {} groups, {} megatiles", groups.len(), megatiles.len());
    }
    let packed = miniz_oxide::deflate::compress_to_vec(&colors, DEFLATE_LEVEL);
    println!("{out}: {} bytes, {} packed", colors.len(), packed.len());
    std::fs::write(out, packed)?;
    Ok(())
}

/// The average colour of a megatile's 32 × 32 pixels.
fn average(megatile: &[u8; MEGATILE_SIZE], vr4: &[u8], wpe: &[u8]) -> [u8; 3] {
    let mut sum = [0u32; 3];
    let mut count = 0;
    for reference in megatile.as_chunks::<4>().0 {
        // The flip does not change the average.
        let index = u32::from_le_bytes(*reference) as usize >> 1;
        let Some(pixels) = vr4.as_chunks::<MINITILE_SIZE>().0.get(index) else { continue };
        for &pixel in pixels {
            // The palette has 4 bytes a colour: red, green, blue and one unused.
            let Some(color) = wpe.as_chunks::<4>().0.get(usize::from(pixel)) else { continue };
            for (total, &part) in sum.iter_mut().zip(color) {
                *total += u32::from(part);
            }
            count += 1;
        }
    }
    sum.map(|total| u8::try_from(total / count.max(1)).expect("an average of bytes is a byte"))
}
