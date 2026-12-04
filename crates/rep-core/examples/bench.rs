//! Measures the full parse (bytes to build order) of each corpus replay,
//! already loaded in memory.
//!
//! Usage: `cargo run --release -p rep-core --example bench`

use std::time::Instant;

fn main() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/corpus");
    let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).collect();
    files.sort();
    const ITER: u32 = 200;
    let mut total = 0.0;
    let mut n = 0;
    for path in files {
        let data = std::fs::read(&path).unwrap();
        if rep_core::container::read_sections(&data).is_err() {
            continue;
        }
        let t = Instant::now();
        let mut skipped = 0;
        for _ in 0..ITER {
            // From raw bytes to the complete build order.
            let bo = rep_core::parse(std::hint::black_box(&data)).unwrap();
            skipped = bo.skipped_blocks;
            std::hint::black_box(bo);
        }
        if skipped > 0 {
            println!("  warning: {skipped} skipped blocks");
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0 / ITER as f64;
        total += ms;
        n += 1;
        println!("{ms:8.3} ms  {:>7} B  {}", data.len(), path.file_name().unwrap().to_string_lossy());
    }
    println!("average: {:.3} ms per replay ({n} replays)", total / n as f64);
}
