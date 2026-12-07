//! Writes a file of the storage to disk, for inspection. Usage: dump_file <path> <out>
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let s = sc_data::casc::Storage::open(std::path::Path::new(r"C:\Program Files (x86)\StarCraft"))?;
    std::fs::write(&a[2], s.read(&a[1])?)?;
    Ok(())
}
