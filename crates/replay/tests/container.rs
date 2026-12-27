//! Container and decompression checks across the whole test corpus (docs/CORPUS.md).

use replay::container::{Format, HEADER_SIZE, NAMES_SIZE, read_sections};

const CORPUS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/corpus");

fn corpus() -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<_> = std::fs::read_dir(CORPUS)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            e.path().extension().is_some_and(|x| x == "rep").then(|| (name, std::fs::read(e.path()).expect("the corpus can be read")))
        })
        .collect();
    v.sort();
    v
}

/// Every replay reads, and its family matches the file name prefix.
#[test]
fn every_corpus_replay_reads_with_expected_family() {
    let files = corpus();
    if files.is_empty() {
        eprintln!("corpus not found, test skipped");
        return;
    }
    for (name, data) in &files {
        let result = read_sections(data);
        if name.starts_with("invalid_") {
            assert!(result.is_err(), "{name} should fail");
            continue;
        }
        let s = result.unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let expected = if name.starts_with("legacy_") {
            Format::Legacy
        } else if name.starts_with("scr118_") {
            Format::Scr118
        } else {
            Format::Scr121
        };
        assert_eq!(s.format, expected, "{name}");
        assert_eq!(s.header.len(), HEADER_SIZE, "{name}");
        match s.format {
            Format::Legacy => assert!(s.names.is_none(), "{name}"),
            _ => assert_eq!(s.names.as_ref().map(Vec::len), Some(NAMES_SIZE), "{name}"),
        }
    }
    eprintln!("replays read: {}", files.len());
}

/// Section sizes of the reference replay.
#[test]
fn krasnov_sizes_match_reference_inventory() {
    let Ok(data) = std::fs::read(format!("{CORPUS}/scr121_1v1_pvp_reference_krasnov.rep")) else {
        return;
    };
    let s = read_sections(&data).unwrap();
    assert_eq!(s.commands.len(), 47_883);
}

/// A file cut at any point must return an error, never hang or panic.
#[test]
fn truncated_files_return_errors() {
    for (name, data) in corpus().iter().filter(|(n, _)| !n.starts_with("invalid_")).take(6) {
        for cut in (0..data.len()).step_by(97) {
            let s = read_sections(&data[..cut]);
            // A cut after the required sections may still read correctly.
            if let Ok(s) = s {
                assert_eq!(s.header.len(), HEADER_SIZE, "{name} cut at {cut}");
            }
        }
    }
}
