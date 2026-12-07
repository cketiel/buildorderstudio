//! Prints each building's placement size and extents from units.dat (game files).
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let s = sc_data::casc::Storage::open(std::path::Path::new(r"C:\Program Files (x86)\StarCraft"))?;
    let b = s.read("arr/units.dat").or_else(|_| s.read("SD/arr/units.dat"))?;
    let u16_at = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
    for id in 106usize..=175 {
        let p = 11284 + id * 4;
        let e = 12580 + id * 8;
        let _ = e;
        println!("        {id} => ({}, {}),", u16_at(p) / 32, u16_at(p + 2) / 32);
    }
    Ok(())
}
