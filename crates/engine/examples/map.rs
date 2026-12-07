//! Prints a replay's map: size, start locations, resources. Usage: map <file.rep>
fn main() {
    let path = std::env::args().nth(1).unwrap();
    let data = std::fs::read(&path).unwrap();
    let s = replay::container::read_sections(&data).unwrap();
    let m = engine::map::Map::parse(&s.map);
    println!("{}x{} starts {:?}", m.width, m.height, m.starts);
    for r in &m.resources {
        println!("{} {} {} {}", r.kind, r.x, r.y, r.amount);
    }
}
