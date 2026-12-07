//! Opens a StarCraft: Remastered installation and lists the game's data files found in ROOT.
//! Usage: cargo run -p sc-data --example casc_probe -- "C:\Program Files (x86)\StarCraft" [filter]

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let root = args.get(1).map(String::as_str).unwrap_or(r"C:\Program Files (x86)\StarCraft");
    let filter = args.get(2).map(String::as_str).unwrap_or("arr/");
    let t = std::time::Instant::now();
    let s = match sc_data::casc::Storage::open(std::path::Path::new(root)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1)
        }
    };
    println!("version {} build {} opened in {:?}", s.version, s.build_key, t.elapsed());
    let mut paths: Vec<&str> = s.paths().filter(|p| p.contains(filter)).collect();
    paths.sort();
    for p in paths.iter().take(60) {
        match s.read(p) {
            Ok(d) => println!("{:>8}  {p}", d.len()),
            Err(e) => println!("   ERROR  {p}: {e}"),
        }
    }
    println!("{} paths match", paths.len());
}
