//! Both decompressors inflate the 633-byte header (corpus described in docs/CORPUS.md).

use replay::decompress::{decompress_dcl, decompress_zlib};

const CORPUS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/corpus");

fn u32_at(b: &[u8], i: usize) -> usize {
    u32::from_le_bytes(b[i..i + 4].try_into().expect("four bytes")) as usize
}

/// Returns the single chunk of the header section that starts at `base`.
fn header_chunk(rep: &[u8], base: usize) -> &[u8] {
    assert_eq!(u32_at(rep, base + 4), 1, "the header must have a single chunk");
    let len = u32_at(rep, base + 8);
    &rep[base + 12..base + 12 + len]
}

#[test]
fn scr121_header_inflates_to_633_bytes() {
    let Ok(rep) = std::fs::read(format!("{CORPUS}/scr121_1v1_pvp_reference_krasnov.rep")) else {
        eprintln!("corpus not found, test skipped");
        return;
    };
    assert_eq!(&rep[12..16], b"seRS");
    // seRS stores a u32 extensions offset between the signature and the header.
    let header = decompress_zlib(header_chunk(&rep, 20)).expect("zlib");
    assert_eq!(header.len(), 633);
}

#[test]
fn legacy_headers_explode_to_633_bytes() {
    let mut checked = 0;
    for entry in std::fs::read_dir(CORPUS).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("legacy_") {
            continue;
        }
        let rep = std::fs::read(entry.path()).unwrap();
        assert_eq!(&rep[12..16], b"reRS", "{name}");
        let header = decompress_dcl(header_chunk(&rep, 16)).expect(&name);
        assert_eq!(header.len(), 633, "{name}");
        checked += 1;
    }
    eprintln!("DCL headers checked: {checked}");
}
