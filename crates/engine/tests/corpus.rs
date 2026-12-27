//! The engine on the test corpus: starting state (reference traces) and whole games.

use engine::Game;
use engine::world::UnitState;
use replay::build_order::Status;
use replay::header::Race;
use replay::ids::UnitType;

/// The replays of the corpus; empty when it is not installed (see docs/CORPUS.md).
fn corpus() -> Vec<std::path::PathBuf> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/corpus");
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .map(|e| e.expect("the corpus can be read").path())
        .filter(|p| p.extension().is_some_and(|e| e == "rep") && !p.to_string_lossy().contains("invalid"))
        .collect();
    v.sort();
    v
}

fn open(path: &std::path::Path) -> Option<(Game, Vec<u8>)> {
    let data = std::fs::read(path).ok()?;
    let sections = replay::container::read_sections(&data).ok()?;
    let header = replay::header::parse_header(&sections).ok()?;
    Some((Game::new(&header, &sections.map, sections.unit_limit), sections.commands.clone()))
}

/// Melee start (ECO-STA-001, SUP-STA-001, LRV-GEN-004): 50 minerals, 4 workers, a town hall,
/// supply 4/10 Terran and 4/9 Protoss and Zerg, an Overlord and 3 larvae for Zerg.
#[test]
fn starting_state() {
    let replays = corpus();
    if replays.is_empty() {
        eprintln!("no replays in tests/corpus; skipped (see docs/CORPUS.md)");
        return;
    }
    let mut players = 0;
    for path in replays {
        let Some((game, _)) = open(&path) else { continue };
        let w = game.world();
        for owner in w.player_ids() {
            let p = &w[owner];
            players += 1;
            assert_eq!((p.stock.minerals, p.stock.gas, p.supply_used_x2), (50, 0, 8), "{}", path.display());
            let count = |k: UnitType| w.units_of(owner).filter(|(_, u)| u.kind == k && u.state == UnitState::Complete).count();
            match p.race {
                Race::Terran => {
                    assert_eq!((count(UnitType::COMMAND_CENTER), count(UnitType::SCV), w.supply_provided_x2(owner)), (1, 4, 20));
                }
                Race::Protoss => assert_eq!((count(UnitType::NEXUS), count(UnitType::PROBE), w.supply_provided_x2(owner)), (1, 4, 18)),
                _ => assert_eq!(
                    (
                        count(UnitType::HATCHERY),
                        count(UnitType::DRONE),
                        count(UnitType::OVERLORD),
                        count(UnitType::LARVA),
                        w.supply_provided_x2(owner)
                    ),
                    (1, 4, 1, 3, 18)
                ),
            }
        }
    }
    assert!(players >= 40);
}

/// Every replay plays to its end without a panic, and produces units.
#[test]
fn whole_games() {
    let replays = corpus();
    if replays.is_empty() {
        eprintln!("no replays in tests/corpus; skipped (see docs/CORPUS.md)");
        return;
    }
    for path in replays {
        let Some((mut game, commands)) = open(&path) else { continue };
        let mut last = 0;
        for cmd in replay::commands::commands(&commands) {
            last = cmd.frame;
            game.feed(&cmd);
        }
        game.run_to(last + 1);
        let started = game.entries().iter().filter(|e| e.start.is_some()).count();
        assert!(last < 1000 || started > 0, "{path:?}: nothing started");
        for e in game.entries() {
            if let (Some(s), Some(d)) = (e.start, e.done) {
                assert!(e.order_frame <= s && s <= d, "{path:?}: {e:?}");
            }
            if e.status == Status::Ok && e.start.is_none() {
                assert!(e.order_frame + 20 > game.frame() || e.source == replay::build_order::Source::Train, "{path:?}: {e:?}");
            }
        }
    }
}
