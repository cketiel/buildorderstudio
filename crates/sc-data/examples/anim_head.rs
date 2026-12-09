//! Prints the header of a unit's HD sprite. Usage: anim_head <unit id>...
use sc_data::dat::{Column, Dat};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let s = sc_data::casc::Storage::open(std::path::Path::new(r"C:\Program Files (x86)\StarCraft"))?;
    let units = Dat::new(s.read("arr/units.dat")?, 19876)?;
    let flingy = Dat::new(s.read("arr/flingy.dat")?, 3135)?;
    let sprites = Dat::new(s.read("arr/sprites.dat")?, 3229)?;
    for a in std::env::args().skip(1) {
        let u: usize = a.parse()?;
        let f = units.get(Column { offset: 0, size: 1, first: 0, count: 228 }, u).unwrap() as usize;
        let sp = flingy.get(Column { offset: 0, size: 2, first: 0, count: 209 }, f).unwrap() as usize;
        let im = sprites.get(Column { offset: 0, size: 2, first: 0, count: 517 }, sp).unwrap() as usize;
        let d = s.read(&format!("anim/main_{im:03}.anim")).unwrap_or_default();
        let h: Vec<u16> = (0..6).map(|i| d.get(i * 2..i * 2 + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))).collect();
        let e: Vec<u16> = (0..12).map(|i| d.get(332 + i * 2..334 + i * 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))).collect();
        println!("unit {u} image {im} len {} head {:?} entry {:?}", d.len(), h, e);
    }
    Ok(())
}
