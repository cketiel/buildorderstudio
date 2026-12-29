//! A replay of the test corpus on its map: the bases, the scouts and the times read from the table.

use maps::{Game, Table};
use replay::header::Race;

/// A Zerg against a Terran on `KnockOut 1.4`; `None` when the corpus is not installed (see docs/CORPUS.md).
fn knockout() -> Option<Vec<u8>> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus/scr121_1v1_zvt_long_knockout.rep");
    std::fs::read(path).ok()
}

#[test]
fn a_replay_finds_its_bases_and_its_scouts() {
    let Some(data) = knockout() else {
        eprintln!("no replays in tests/corpus; skipped (see docs/CORPUS.md)");
        return;
    };
    let game = Game::from_replay(&data, Table::builtin()).unwrap().expect("KnockOut 1.4 is in the table");
    assert_eq!(game.map().title, "KnockOut 1.4");
    let bases: Vec<(Race, Option<u8>)> = game.sides().iter().filter(|s| s.base.is_some()).map(|s| (s.race, s.base)).collect();
    // The Zerg starts at 11 o'clock (base 1), the Terran at 5 (base 4).
    assert_eq!(bases, vec![(Race::Zerg, Some(1)), (Race::Terran, Some(4))]);
    let zerg = game.sides().iter().find(|s| s.race == Race::Zerg).unwrap();
    let terran = game.sides().iter().find(|s| s.race == Race::Terran).unwrap();
    // Each scout looked somewhere else first, so it saw the enemy later than going straight.
    for (side, enemy) in [(zerg, 4), (terran, 1)] {
        let review = game.review(side, enemy).expect("both players sent a scout");
        assert_eq!(review.visits.first(), Some(&3), "both looked at 1 o'clock first");
        assert!(review.seen.unwrap() > review.straight.unwrap());
        assert_eq!(review.straight, game.seen(side.base.unwrap(), enemy, replay::data::worker(side.race)).map(|f| review.left + f));
    }
}

#[test]
fn a_map_that_is_not_in_the_table_gives_nothing() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus/scr121_6p_ums_chinese_names.rep");
    let Ok(data) = std::fs::read(path) else { return };
    assert!(Game::from_replay(&data, Table::builtin()).unwrap().is_none());
}
