//! The header matches screp across the whole test corpus.
//!
//! Reference files: `tests/reference/<name>.header.txt`, written by
//! `scripts/make-reference.ps1`.
//!
//! Accepted differences: we strip colour codes, and where screp could not
//! decode a text (U+FFFD) we only check that ours is not empty.

use replay::container::read_sections;
use replay::header::{Race, parse_header};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests");

/// Removes control characters, as our decoder does.
fn clean(s: &str) -> String {
    s.chars().filter(|&c| c >= ' ').collect()
}

/// Compares a decoded text with screp's, allowing for undecodable references.
fn check_text(name: &str, field: &str, ours: &str, theirs: &str) {
    if theirs.contains('\u{FFFD}') {
        assert!(!ours.is_empty(), "{name}: empty {field}");
    } else {
        assert_eq!(ours, clean(theirs), "{name}: {field}");
    }
}

fn race_id(r: Race) -> u8 {
    match r {
        Race::Zerg => 0,
        Race::Terran => 1,
        Race::Protoss => 2,
        Race::Other(x) => x,
    }
}

#[test]
fn headers_match_screp() {
    let Ok(dir) = std::fs::read_dir(format!("{ROOT}/corpus")) else { return };
    let mut checked = 0;
    for entry in dir.flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        let stem = file.trim_end_matches(".rep");
        let Ok(reference) = std::fs::read_to_string(format!("{ROOT}/reference/{stem}.header.txt")) else {
            continue;
        };
        let data = std::fs::read(entry.path()).unwrap();
        let h = parse_header(&read_sections(&data).unwrap()).unwrap();

        let mut players = Vec::new();
        for line in reference.lines() {
            let (key, value) = line.split_once('=').unwrap();
            match key {
                "engine" => assert_eq!(h.engine.to_string(), value, "{stem}: engine"),
                "frames" => assert_eq!(h.frames.to_string(), value, "{stem}: frames"),
                "type" => assert_eq!(h.game_type.to_string(), value, "{stem}: type"),
                // width/height: screp corrects them with the map DIM section, which we do not read.
                "speed" => assert_eq!(h.speed.to_string(), value, "{stem}: speed"),
                "title" => check_text(stem, "title", &h.title, value),
                "host" => check_text(stem, "host", &h.host, value),
                "map" => check_text(stem, "map", &h.map_name, value),
                "player" => players.push(value.to_owned()),
                _ => {}
            }
        }
        assert_eq!(h.players.len(), players.len(), "{stem}: player count");
        for (p, r) in h.players.iter().zip(&players) {
            let f: Vec<&str> = r.splitn(6, '|').collect();
            let ours = [p.slot_id.to_string(), p.id.to_string(), p.kind.to_string(), race_id(p.race).to_string(), p.team.to_string()];
            assert_eq!(ours.as_slice(), &f[..5], "{stem}: player {}", p.name);
            check_text(stem, "name", &p.name, f[5]);
        }
        checked += 1;
    }
    eprintln!("headers compared: {checked}");
}

/// Player IDs and slots of the reference replay.
#[test]
fn krasnov_ids_and_slots() {
    let Ok(data) = std::fs::read(format!("{ROOT}/corpus/scr121_1v1_pvp_reference_krasnov.rep")) else { return };
    let h = parse_header(&read_sections(&data).unwrap()).unwrap();
    let mut pairs: Vec<(u8, u16)> = h.players.iter().map(|p| (p.id, p.slot_id)).collect();
    pairs.sort_unstable();
    assert_eq!(pairs, [(0, 1), (1, 3)]);
    assert_eq!(h.map_name, "Deja Vu SE 2.0");
    assert_eq!(h.frames, 16_198);
}
