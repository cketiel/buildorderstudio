//! Measures the full parse (bytes to build order) of each corpus replay,
//! already loaded in memory.
//!
//! Usage: `cargo run --release -p replay --example bench`

use std::error::Error;
use std::hint::black_box;
use std::time::Instant;

/// Parses of each replay.
const ITERATIONS: u32 = 200;

fn main() -> Result<(), Box<dyn Error>> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/corpus");
    let mut files: Vec<_> = std::fs::read_dir(dir)?.flatten().map(|e| e.path()).collect();
    files.sort();
    let mut total = 0.0;
    let mut count = 0;
    for path in files {
        let data = std::fs::read(&path)?;
        if replay::container::read_sections(&data).is_err() {
            continue;
        }
        let t = Instant::now();
        let mut skipped = 0;
        for _ in 0..ITERATIONS {
            // From raw bytes to the complete build order.
            let bo = replay::parse(black_box(&data))?;
            skipped = bo.skipped_blocks;
            black_box(bo);
        }
        if skipped > 0 {
            println!("  warning: {skipped} skipped blocks");
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0 / f64::from(ITERATIONS);
        total += ms;
        count += 1;
        println!("{ms:8.3} ms  {:>7} B  {}", data.len(), path.file_name().unwrap_or_default().to_string_lossy());
    }
    println!("average: {:.3} ms per replay ({count} replays)", total / f64::from(count));
    Ok(())
}
