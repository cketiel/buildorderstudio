//! Build order checks across the whole test corpus.

use replay::build_order::{Item, Status};

const CORPUS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/corpus");

fn corpus() -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<_> = std::fs::read_dir(CORPUS)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            (e.path().extension().is_some_and(|x| x == "rep") && !name.starts_with("invalid_"))
                .then(|| (name, std::fs::read(e.path()).expect("the corpus can be read")))
        })
        .collect();
    v.sort();
    v
}

/// Invariants that must hold for any replay.
#[test]
fn invariants_hold_across_corpus() {
    for (name, data) in corpus() {
        let bo = replay::parse(&data).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        // The game mode is the second field of the file name (docs/CORPUS.md).
        if name.split('_').nth(1) == Some("1v1") {
            assert!(bo.is_1v1(), "{name}: {} players with a build order", bo.players.len());
        }
        for pb in &bo.players {
            let mut last = 0;
            for e in &pb.events {
                assert!(e.frame >= last, "{name}: events out of order");
                last = e.frame;
                assert!(e.done_frame >= e.frame, "{name}: completion before the order");
                assert!(e.level <= 3, "{name}: level {}", e.level);
                if e.status == Status::Ok && matches!(e.item, Item::Unit(_)) {
                    assert!(e.supply_x2 <= e.supply_cap_x2 || e.supply_cap_x2 == 400, "{name}: {} without supply", e.name());
                }
            }
        }
    }
}

/// In games against the computer only the human player issues commands.
#[test]
fn computers_have_no_build_order() {
    for (name, data) in corpus().into_iter().filter(|(n, _)| n.contains("_vs_computer_")) {
        let bo = replay::parse(&data).unwrap();
        assert!(bo.players.len() <= 1, "{name}: {} players", bo.players.len());
    }
}

/// Known opening of the reference replay.
#[test]
fn krasnov_opening() {
    let Ok(data) = std::fs::read(format!("{CORPUS}/scr121_1v1_pvp_reference_krasnov.rep")) else { return };
    let bo = replay::parse(&data).unwrap();
    assert!(bo.is_1v1());
    for pb in &bo.players {
        let ok: Vec<_> = pb.events.iter().filter(|e| e.status == Status::Ok).collect();
        // First building: Pylon at 8 supply, around the 50 second mark.
        let pylon = ok.iter().find(|e| matches!(e.item, Item::Building(_))).unwrap();
        assert_eq!(pylon.name(), "Pylon", "{}", pb.player.name);
        assert_eq!(pylon.supply(), 8, "{}", pb.player.name);
        assert!((1150..1300).contains(&pylon.frame), "{}: {}", pb.player.name, pylon.frame);
        // Gateway before Cybernetics Core.
        let pos = |n: &str| ok.iter().position(|e| e.name() == n).unwrap();
        assert!(pos("Gateway") < pos("Cybernetics Core"), "{}", pb.player.name);
    }
}

/// Krasnov sends a Probe to scout at frame 1659 (1:09.7); `El_Probe` at 1:20.
/// Krasnov sends a second Probe at 1:59.
#[test]
fn krasnov_scouts() {
    let Ok(data) = std::fs::read(format!("{CORPUS}/scr121_1v1_pvp_reference_krasnov.rep")) else { return };
    let bo = replay::parse(&data).unwrap();
    let krasnov = bo.players.iter().find(|p| p.player.name.contains("Krasnov")).unwrap();
    let scouts = |p: &replay::build_order::PlayerBuild| -> Vec<u32> {
        p.events.iter().filter(|e| e.item == replay::build_order::Item::Scout).map(|e| e.frame).collect()
    };
    // The first scout, then a second one at 1:59.
    assert_eq!(scouts(krasnov), vec![1659, 2843]);
    assert!(bo.players.iter().all(|p| (1..=2).contains(&scouts(p).len())));
}
