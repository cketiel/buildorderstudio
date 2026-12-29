//! Tests of the `.bo` file.

use super::*;
use replay::build_order::{Item, Status};
use replay::data::{self, Kind};
use replay::ids::{UnitType, UpgradeType};
use replay::position::{Position, TilePosition};

#[test]
fn a_later_gateway_pushes_its_zealot() {
    let gate = data::total_time(UnitType::GATEWAY);
    let mut f = BoFile { race: Some(Race::Protoss), ..Default::default() };
    f.steps = vec![
        Step::new(1000, Item::Building(UnitType::PYLON), 0),
        Step::new(2000, Item::Building(UnitType::GATEWAY), 0),
        Step::new(2000 + gate + 50, Item::Unit(UnitType::ZEALOT), 0),
        Step::new(2100, Item::Building(UnitType::PYLON), 0),
    ];
    let (i, pushed) = f.move_step_pushing(1, 2200);
    assert_eq!(i, 2);
    assert_eq!(pushed, [StepMove { item: Item::Unit(UnitType::ZEALOT), level: 0, from: 2000 + gate + 50, to: 2200 + gate + 50 }]);
    assert_eq!(f.steps.iter().map(|s| s.frame).collect::<Vec<_>>(), vec![1000, 2100, 2200, 2200 + gate + 50]);
    // Earlier: alone.
    let (_, pushed) = f.move_step_pushing(2, 2000);
    assert_eq!(pushed, []);
}

/// The build order a document shows as an example, in a block of text.
fn example(document: &str) -> &str {
    let from = document.find(MAGIC).expect("the document has an example");
    let text = &document[from..];
    &text[..text.find("```").expect("the block of the example ends")]
}

#[test]
fn the_examples_of_the_documents_are_files_as_the_application_writes_them() {
    let documents = [include_str!("../../../../README.md"), include_str!("../../../../README.es.md")];
    for text in documents.map(|document| example(document).replace("\r\n", "\n")) {
        assert_eq!(BoFile::parse(&text).unwrap().to_text(), text);
    }
    // The reference shows lines the application would write otherwise, as its columns.
    let reference = BoFile::parse(example(include_str!("../../../../docs/FILE-FORMATS.md"))).unwrap();
    assert_eq!((reference.sides(), reference.steps.len()), (2, 6));
}

#[test]
fn help_sections_round_trip() {
    let text = "BuildOrderStudio build-order 1\ntitle = X\nrace = Zerg\n\n[steps]\n0:00    0      4/9     Drone\n\n\
                [help es]\n## Misión\n\nPresión temprana.\n\\[nota] entre corchetes\n  \\[sangrado]\n\n[help en]\n## Mission\n\n[future]\nkept\n";
    let f = BoFile::parse(text).unwrap();
    assert_eq!(f.help.len(), 2);
    assert_eq!(f.help_in("es"), Some("## Misión\n\nPresión temprana.\n[nota] entre corchetes\n  [sangrado]"));
    assert_eq!(f.help_in("en"), Some("## Mission"));
    let again = BoFile::parse(&f.to_text()).unwrap();
    assert_eq!(again, f);
    assert!(f.to_text().contains("\\[nota]"));
    assert!(f.to_text().contains("[future]\nkept"));
}

#[test]
fn contributors() {
    let mut f = BoFile::parse("BuildOrderStudio build-order 1\ncontributor = Build Order Studio | first version | 2026-12-01\n\n[steps]\n")
        .unwrap();
    f.add_contributor(&Contributor {
        name: "Flash".into(),
        what: "timings | variation 2".into(),
        date: "2026-12-05".into(),
        link: String::new(),
    });
    let c = BoFile::parse(&f.to_text()).unwrap().contributors();
    assert_eq!(c.len(), 2);
    assert_eq!(c[0].name, "Build Order Studio");
    assert_eq!(
        c[1],
        Contributor { name: "Flash".into(), what: "timings / variation 2".into(), date: "2026-12-05".into(), link: String::new() }
    );
    assert_eq!(Contributor::parse("A | b | 2026-01-01 | https://x.y").unwrap().link, "https://x.y");
    assert_eq!(Contributor::parse(" | x"), None);
}

fn sample() -> BoFile {
    let mut lost = Step::new(5000, Item::Building(UnitType::NEXUS), 0);
    lost.status = Status::Lost;
    lost.end_frame = Some(9000);
    let mut manual = Step::new(6000, Item::Unit(UnitType::PROBE), 0);
    manual.supply_x2 = 40;
    manual.cap_x2 = 50;
    manual.manual_supply = true;
    BoFile {
        origin: Origin::Edited,
        title: "2 Gate Zealot".into(),
        race: Some(Race::Protoss),
        matchup: "PvZ".into(),
        player: "Krasnov".into(),
        map: "Apolo".into(),
        replay: "game.rep".into(),
        length: 16320,
        tags: "early, aggressive".into(),
        notes: "Line one\nLine two with a \\ and a |".into(),
        steps: vec![
            Step { supply_x2: 16, cap_x2: 18, ..Step::new(1197, Item::Building(UnitType::PYLON), 0) },
            Step { supply_x2: 24, cap_x2: 34, note: "To the natural | fast".into(), ..Step::new(2941, Item::Unit(UnitType::ZEALOT), 0) },
            lost,
            manual,
            Step { supply_x2: 61, cap_x2: 100, ..Step::new(9000, Item::Upgrade(UpgradeType::TERRAN_INFANTRY_ARMOR), 2) },
        ],
        ..Default::default()
    }
}

#[test]
fn two_players_and_colours_round_trip() {
    let mut f = sample();
    f.color = Some(1);
    f.opponent = Some(Box::new(BoFile {
        player: "Zerg X".into(),
        race: Some(Race::Zerg),
        color: Some(0),
        steps: vec![Step { supply_x2: 8, cap_x2: 18, ..Step::new(300, Item::Unit(UnitType::DRONE), 0) }],
        ..Default::default()
    }));
    let text = f.to_text();
    assert!(text.contains(
        "color = blue
opponent = Zerg X
opponent-race = Zerg
opponent-color = red
"
    ));
    assert!(text.contains(
        "
[opponent-steps]
"
    ));
    let back = BoFile::parse(&text).unwrap();
    assert_eq!(back, f);
    assert_eq!(back.sides(), 2);
    assert_eq!(back.races_matchup(), "PvZ");
    let bo = back.to_build_order();
    assert_eq!(bo.players.len(), 2);
    assert_eq!(bo.players[1].player.color, Some(0));
}

#[test]
fn round_trip() {
    let f = sample();
    let text = f.to_text();
    assert!(text.starts_with("BuildOrderStudio build-order 1\n"));
    assert!(text.contains("0:50    1197   8/9     Pylon\n"), "{text}");
    assert!(text.contains("30.5/50"), "{text}");
    assert!(text.contains("Nexus [lost 9000]\n"), "{text}");
    assert!(text.contains("20/25*"), "{text}");
    assert!(text.contains("origin = edited\n"), "{text}");
    assert_eq!(BoFile::parse(&text).unwrap(), f);
}

#[test]
fn unknown_keys_and_sections_are_kept() {
    let text = "BuildOrderStudio build-order 1\ntitle = X\ncolour = red\n\n[steps]\n0:00 0 4/9 Probe\n\n[study-notes]\nkept as it is\n";
    let f = BoFile::parse(text).unwrap();
    assert_eq!(f.steps.len(), 1);
    let again = f.to_text();
    assert!(again.contains("colour = red\n"));
    assert!(again.contains("[study-notes]\nkept as it is\n"));
    assert_eq!(BoFile::parse(&again).unwrap(), f);
}

#[test]
fn variations_and_anchors_round_trip() {
    let text = "BuildOrderStudio build-order 1\nrace = Zerg\n\n[steps]\n0:00 0 4/9 Drone\n0:50 1200 9/9 Spawning Pool\n1:40 2400 8/9 Zergling @done(Spawning Pool)\n\n\
[variation \"vs 9 pool\" from 3]\n1:00 1400 8/9 Drone\n\n\
[variation 1.1 \"Deeper\" from 2]\ntrigger = 1:30 | Two Gateways\n1:30 2100 9/9 Creep Colony @pct(50 Spawning Pool)\n\n\
[variation-opponent 1.1]\n1:20 1900 10/17 Gateway\n";
    let f = BoFile::parse(text).unwrap();
    assert_eq!(f.steps[2].anchor, Some(Anchor::Done(Item::Building(UnitType::SPAWNING_POOL), 0)));
    assert_eq!(f.variations.len(), 2);
    assert_eq!(f.variations[0].id, "1");
    let deep = &f.variations[1];
    assert_eq!((deep.parent(), deep.number(), deep.trigger_parts()), (Some("1"), "1", ("1:30", "Two Gateways")));
    assert_eq!(deep.opponent_steps.len(), 1);
    // 1.1 keeps step 1 of variation 1's line (Drone), then its own step.
    let line: Vec<Item> = f.line(Some("1.1")).iter().map(|s| s.item).collect();
    assert_eq!(line, [Item::Unit(UnitType::DRONE), Item::Building(UnitType::CREEP_COLONY)]);
    assert_eq!(f.line(Some("1")).len(), 3);
    assert_eq!(f.branches_of(None).count(), 1);
    let back = BoFile::parse(&f.to_text()).unwrap();
    assert_eq!(back, f);
    assert_eq!(f.to_build_order_with(Some("1.1"), &|_| None, "Variation").players.len(), 2);
}

#[test]
fn variation_opponent_by_id_round_trips() {
    let text = "BuildOrderStudio build-order 1
race = Protoss
matchup = PvZ

[steps]
0:00 0 4/9 Probe

[variation 1 \"vs 9 Pool\" from 1]
0:10 238 4/9 Pylon

[variation-opponent 1]
id = zvp-9-pool
";
    let f = BoFile::parse(text).unwrap();
    assert_eq!(f.variations[0].opponent_id, "zvp-9-pool");
    assert_eq!(f.variations[0].opponent_steps, []);
    let again = BoFile::parse(&f.to_text()).unwrap();
    assert_eq!(again.variations[0].opponent_id, "zvp-9-pool");
}

#[test]
fn places_are_kept_and_raise_the_version() {
    let text =
        "BuildOrderStudio build-order 2\n[steps]\n2:00 2857 12/18 Hatchery @done(Spawning Pool) @at(natural) [lost 9000] | in base\n";
    let mut f = BoFile::parse(text).unwrap();
    assert_eq!(f.steps[0].place, Some(Place::Natural));
    assert_eq!(f.steps[0].anchor, Some(Anchor::Done(Item::Building(UnitType::SPAWNING_POOL), 0)));
    assert_eq!((f.steps[0].status, f.steps[0].note.as_str()), (Status::Lost, "in base"));
    assert!(f.to_text().starts_with("BuildOrderStudio build-order 2\n"));
    assert_eq!(BoFile::parse(&f.to_text()).unwrap(), f);
    // Without places the file is still one an older version reads.
    f.steps[0].place = None;
    assert!(f.to_text().starts_with("BuildOrderStudio build-order 1\n"));
    for place in Place::ALL {
        assert_eq!(Place::from_name(place.name()), Some(place));
    }
    let bad = text.replace("natural", "moon");
    assert_eq!(BoFile::parse(&bad), Err(Error::BadStep(3)));
}

#[test]
fn tiles_are_kept_with_their_map() {
    let text = "BuildOrderStudio build-order 2\nmap-id = 341d08ab7c26f300\nstart = 288,272\n\n[steps]\n2:00 2857 12/18 Barracks @at(main) @tile(12,34)\n";
    let mut f = BoFile::parse(text).unwrap();
    assert_eq!(f.steps[0].tile, Some(TilePosition::new(12, 34)));
    let mut on = f.tile_map().unwrap();
    assert_eq!((on.map.as_str(), on.start, on.enemy_start), ("341d08ab7c26f300", Position { x: 288, y: 272 }, None));
    on.enemy_start = Some(Position { x: 3808, y: 3792 });
    f.set_tile_map(&on);
    let again = BoFile::parse(&f.to_text()).unwrap();
    assert_eq!((again.tile_map(), &again), (Some(on), &f));
    assert_eq!(BoFile::parse(&text.replace("12,34", "12")), Err(Error::BadStep(6)));
}

#[test]
fn errors_name_the_line() {
    assert_eq!(BoFile::parse("hello"), Err(Error::NotBuildOrder));
    assert_eq!(BoFile::parse("BuildOrderStudio build-order 9"), Err(Error::NewerVersion(9)));
    assert_eq!(BoFile::parse("BuildOrderStudio build-order 1\n[steps]\n0:00 x 4/9 Probe"), Err(Error::BadStep(3)));
    assert_eq!(BoFile::parse("BuildOrderStudio build-order 1\n\n[steps]\n0:00 0 4/9 Banana"), Err(Error::UnknownItem(4, "Banana".into())));
}

#[test]
fn every_item_name_reads_back() {
    for d in data::UNITS {
        let item = if d.kind == Kind::Building { Item::Building(d.id) } else { Item::Unit(d.id) };
        assert_eq!(item_from_name(&item_name(item, 0)), Some((item, 0)), "{}", d.name);
    }
    for d in data::TECHS {
        assert_eq!(item_from_name(d.name), Some((Item::Tech(d.id), 0)), "{}", d.name);
    }
    for d in data::UPGRADES.iter().filter(|d| d.max_level() == 1) {
        assert_eq!(item_from_name(d.name), Some((Item::Upgrade(d.id), 0)), "{}", d.name);
    }
    for d in data::UPGRADES.iter().filter(|d| d.max_level() > 1) {
        for level in 1..=3 {
            assert_eq!(item_from_name(&item_name(Item::Upgrade(d.id), level)), Some((Item::Upgrade(d.id), level)), "{}", d.name);
        }
    }
}

#[test]
fn replays_become_build_orders_and_back() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/corpus");
    let mut checked = 0;
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten().take(20) {
        let Ok(bytes) = std::fs::read(entry.path()) else { continue };
        let Ok(bo) = replay::parse(&bytes) else { continue };
        for i in 0..bo.players.len() {
            let f = BoFile::from_replay(&bo, i, "x.rep");
            let back = BoFile::parse(&f.to_text()).unwrap();
            assert_eq!(back, f);
            let doc = back.to_build_order();
            let all = &bo.players[i].events;
            assert_eq!(doc.players[0].events.len(), all.len());
            for (a, b) in doc.players[0].events.iter().zip(all) {
                assert_eq!((a.frame, a.item, a.supply_x2), (b.frame, b.item, b.supply_x2));
                assert!(a.level == b.level || b.level == 0);
                assert_eq!((a.status, a.end_frame), (b.status, b.end_frame));
                assert_eq!(a.source, b.source, "{:?}", a.item);
            }
            checked += 1;
        }
    }
    if checked == 0 {
        eprintln!("no replays in tests/corpus; skipped (see docs/CORPUS.md)");
    }
}

#[test]
fn supply_is_worked_out_from_the_steps() {
    let mut f = BoFile { race: Some(Race::Protoss), ..Default::default() };
    for (frame, id) in [(66, UnitType::PROBE), (1350, UnitType::PYLON), (1500, UnitType::PROBE), (2400, UnitType::PROBE)] {
        let item = if id == UnitType::PYLON { Item::Building(id) } else { Item::Unit(id) };
        f.insert_step(Step::new(frame, item, 0));
    }
    f.recompute_supply();
    let got: Vec<(u16, u16)> = f.steps.iter().map(|s| (s.supply_x2 / 2, s.cap_x2 / 2)).collect();
    // The Pylon takes 450 frames: done at 1800.
    assert_eq!(got, [(4, 9), (5, 9), (5, 9), (6, 17)]);
    assert_eq!(f.supply_warnings(), []);
    // A typed supply stays, the steps after it count from it, and it is
    // pointed out when it is not what the steps give.
    f.steps[2].supply_x2 = 14;
    f.steps[2].manual_supply = true;
    f.recompute_supply();
    assert_eq!((f.steps[2].supply_x2, f.steps[3].supply_x2), (14, 16));
    assert_eq!(f.supply_warnings(), [SupplyWarning { step: 2, supply_x2: 10, cap_x2: 18 }]);
    let i = f.move_step(3, 100);
    assert_eq!((i, f.steps[1].frame), (1, 100));
}

#[test]
fn clocks_read_back() {
    assert_eq!(parse_clock("0:50"), Some(1191));
    assert_eq!(parse_clock(&clock(2941)), Some(2929));
    assert_eq!(parse_clock("1:05.5"), Some(1560));
    assert_eq!(parse_clock("90"), Some(2143));
    assert_eq!(parse_clock("1:75"), None);
    assert_eq!(parse_clock("a:00"), None);
    assert_eq!(parse_clock(""), None);
}

#[test]
fn file_names_are_safe() {
    assert_eq!(file_name("a/b: c?"), "a_b_ c_.bo");
    assert_eq!(file_name("  "), "build order.bo");
    assert_eq!(default_name("Krasnov", "Apolo"), "Krasnov - Apolo");
    assert_eq!(default_name("Krasnov", ""), "Krasnov");
}

#[test]
fn set_values_keeps_the_place() {
    let mut f = BoFile::parse(
        "BuildOrderStudio build-order 1
id = a
type = aggressive
era = both

[steps]
",
    )
    .unwrap();
    f.set_values("type", &["all-in"]);
    assert!(f.to_text().contains(
        "id = a
type = all-in
era = both
"
    ));
}
