//! Command-line tools: each runs without opening a window and returns the
//! process exit code. They are thin wrappers over the `buildorder`,
//! `buildorder-store` and `maps` crates.
//!
//! | Option | Does |
//! | --- | --- |
//! | `--retime <files>` | Recalculates the times of hand-written build orders |
//! | `--suggest` | Correction suggestions for a build order line from replays |
//! | `--identify` | Which build order each player of each replay followed |
//! | `--rename-id` | Changes a build order id everywhere in a database clone |
//! | `--missing-help` | Lists the help pages missing per language |
//! | `--export-proposal`, `--import-proposal` | Proposal files (`.bop`) |
//! | `--map-times <file.rep>` | Travel times measured on a replay's map (`--list`: the known maps) |

use std::path::Path;

use buildorder::{bo, proposal};
use buildorder_store::{checkout, corrections, database, identify, maintainer};

/// Runs the command named by the first argument, if it is one of the tools.
/// Returns `None` when the arguments are for the window instead.
pub(crate) fn run(args: &[String]) -> Option<i32> {
    let rest = args.get(1..).unwrap_or_default();
    Some(match args.first()?.as_str() {
        "--retime" => retime(rest),
        "--suggest" => suggest(rest),
        "--identify" => identify(rest),
        "--rename-id" => rename_id(rest),
        "--missing-help" => missing_help(rest),
        "--export-proposal" => export_proposal(rest),
        "--import-proposal" => import_proposal(rest),
        "--map-times" => map_times(rest),
        _ => return None,
    })
}

/// `--retime <files>`: recalculates the times of build orders written by hand
/// (not those saved from a replay). Exit code: the number of files that failed.
fn retime(paths: &[String]) -> i32 {
    let mut failed = 0;
    for path in paths {
        let done = std::fs::read_to_string(path).ok().and_then(|text| bo::BoFile::parse(&text).ok()).filter(|f| f.replay.is_empty()).map(
            |mut f| {
                f.retime();
                std::fs::write(path, f.to_text()).is_ok()
            },
        );
        if done != Some(true) {
            eprintln!("{path}: not retimed");
            failed += 1;
        }
    }
    failed
}

/// `--suggest <folder> --db <root> --build <id> [--line <id>] [--min-score 0.7]`.
fn suggest(args: &[String]) -> i32 {
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    let (Some(folder), Some(root), Some(build)) = (args.first(), opt("--db"), opt("--build")) else {
        eprintln!("usage: --suggest <folder> --db <root> --build <id> [--line <id>] [--min-score 0.7]");
        return 2;
    };
    let min = opt("--min-score").and_then(|v| v.parse().ok()).unwrap_or(0.7);
    let line = opt("--line").map_or("", String::as_str);
    let db = match database::Database::load(Path::new(root)) {
        Ok(db) => db,
        Err(e) => {
            eprintln!("{root}: {e}");
            return 1;
        }
    };
    match corrections::for_line(Path::new(folder), &db, build, line, min) {
        Ok(line) => {
            if line.suggestions.is_empty() {
                println!("No suggestions (no replay follows the line, or it already matches them).");
            }
            for s in &line.suggestions {
                println!("{}", crate::strings::describe_suggestion(s, &line.steps));
                for r in &s.replays {
                    println!("    {r}");
                }
            }
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

/// `--identify <folder> --db <root> [--build <id>] [--min-score 0.7] [--csv]`.
fn identify(args: &[String]) -> i32 {
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    let (Some(folder), Some(root)) = (args.first(), opt("--db")) else {
        eprintln!("usage: --identify <folder> --db <root> [--build <id>] [--min-score 0.7] [--csv]");
        return 2;
    };
    let min = opt("--min-score").and_then(|v| v.parse().ok()).unwrap_or(0.7);
    let db = match database::Database::load(Path::new(root)) {
        Ok(db) => db,
        Err(e) => {
            eprintln!("{root}: {e}");
            return 1;
        }
    };
    let rows = identify::identify(Path::new(folder), &db, opt("--build").map(String::as_str), min);
    if args.iter().any(|a| a == "--csv") {
        print!("{}", identify::to_csv(&rows));
        return 0;
    }
    for r in &rows {
        if r.found.is_empty() {
            println!("{}\t{}\t{}\t-", r.replay, r.player, r.matchup);
        }
        for m in &r.found {
            let line = if m.line.is_empty() { String::new() } else { format!(" ({})", m.line) };
            println!("{}\t{}\t{}\t{}{line}\t{:.2}", r.replay, r.player, r.matchup, m.build, m.score);
        }
    }
    0
}

/// `--rename-id <old> <new> --db <root>`.
fn rename_id(args: &[String]) -> i32 {
    let root = args.iter().position(|a| a == "--db").and_then(|i| args.get(i + 1));
    let (Some(old), Some(new), Some(root)) = (args.first(), args.get(1), root) else {
        eprintln!("usage: --rename-id <old> <new> --db <root>");
        return 2;
    };
    match maintainer::rename_id(Path::new(root), old, new) {
        Ok(files) => {
            for f in &files {
                println!("{f}");
            }
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

/// `--missing-help --db <root>`.
fn missing_help(args: &[String]) -> i32 {
    let Some(root) = args.iter().position(|a| a == "--db").and_then(|i| args.get(i + 1)) else {
        eprintln!("usage: --missing-help --db <root>");
        return 2;
    };
    let mut total = 0;
    for (lang, ids) in maintainer::missing_help(Path::new(root)) {
        println!("{lang}: {} missing", ids.len());
        for id in &ids {
            println!("  {id}");
        }
        total += ids.len();
    }
    i32::from(total > 0)
}

/// `--export-proposal <out.bop> --db <root> --name N [--contact C] [--comment C] <paths…>`.
/// Paths are relative to the database root; a missing one is listed as deleted.
fn export_proposal(args: &[String]) -> i32 {
    let (Some(out), Some(root), Some(name)) = (args.first(), flag(args, "--db"), flag(args, "--name")) else {
        eprintln!("usage: --export-proposal <out.bop> --db <root> --name <name> [--contact c] [--comment c] <paths…>");
        return 2;
    };
    let root = Path::new(&root);
    let mut p = proposal::Proposal {
        contributor: name,
        contact: flag(args, "--contact").unwrap_or_default(),
        comment: flag(args, "--comment").unwrap_or_default(),
        base_version: checkout::base_version(root),
        app_version: env!("CARGO_PKG_VERSION").into(),
        date: checkout::today(),
        ..Default::default()
    };
    let mut skip = false;
    for a in &args[1..] {
        if skip {
            skip = false;
            continue;
        }
        if a.starts_with("--") {
            skip = true;
            continue;
        }
        let rel = a.replace('\\', "/");
        match std::fs::read(root.join(&rel)) {
            Ok(data) => p.files.push(support::zip::File { path: rel, data }),
            Err(_) => p.deleted.push(rel),
        }
    }
    let written = p.to_bytes().map_err(checkout::Error::from).and_then(|b| Ok(std::fs::write(out, b)?));
    match written {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

/// `--import-proposal <file.bop> --db <root> [--dry-run]`.
fn import_proposal(args: &[String]) -> i32 {
    let (Some(file), Some(root)) = (args.first(), flag(args, "--db")) else {
        eprintln!("usage: --import-proposal <file.bop> --db <root> [--dry-run]");
        return 2;
    };
    let root = Path::new(&root);
    let read = std::fs::read(file).map_err(checkout::Error::from).and_then(|b| Ok(proposal::Proposal::from_bytes(&b)?));
    let p = match read {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{file}: {e}");
            return 1;
        }
    };
    println!("contributor: {}", p.contributor);
    if !p.contact.is_empty() {
        println!("contact: {}", p.contact);
    }
    println!("comment: {}", p.comment);
    let current = checkout::base_version(root);
    println!("made against: {} (checkout: {current})", p.base_version);
    for line in checkout::changes(&p, root) {
        println!("  {line}");
    }
    if args.iter().any(|a| a == "--dry-run") {
        return 0;
    }
    match checkout::apply(&p, root) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

/// `--map-times <file.rep>`: the travel times measured on the map of a replay, or `--map-times --list`:
/// the maps that have them. Exit code 1 when the map is not in the table.
fn map_times(args: &[String]) -> i32 {
    use maps::{Outcome, Route, Table, Waypoints};
    let table = Table::builtin();
    let Some(path) = args.first() else {
        eprintln!("usage: --map-times <file.rep> | --map-times --list");
        return 2;
    };
    if path == "--list" {
        for map in table.maps() {
            println!("{}\t{}\t{}", map.id, map.title, map.aka);
        }
        return 0;
    }
    let sections = match std::fs::read(path)
        .map_err(|e| e.to_string())
        .and_then(|d| replay::container::read_sections(&d).map_err(|e| e.to_string()))
    {
        Ok(sections) => sections,
        Err(e) => {
            eprintln!("{path}: {e}");
            return 1;
        }
    };
    let id = maps::MapId::of_chk(&sections.map);
    let Some(map) = table.map(id) else {
        println!("{path}: no times measured for this map ({id})");
        return 1;
    };
    let aka = if map.aka.is_empty() { String::new() } else { format!(" ({})", map.aka) };
    println!("{}{aka}, {}x{} tiles, map {id}", map.title, map.width, map.height);
    for base in &map.bases {
        let confirmed = if base.natural_confirmed { "taken there in replays" } else { "not confirmed" };
        println!(
            "  base {} at {} o'clock: main {},{}, natural {},{} ({confirmed})",
            base.number, base.clock, base.main.x, base.main.y, base.natural.x, base.natural.y
        );
    }
    let clock_of = |number: u8| map.bases.iter().find(|b| b.number == number).map_or(0, |b| b.clock);
    let time = |frames: Option<u32>| frames.map_or_else(|| "-".to_string(), |f| format!("{} ({f})", bo::clock(f)));
    for (route, title) in [
        (Route::MainToMain, "Main to main"),
        (Route::NaturalToNatural, "Natural to natural"),
        (Route::MainToOwnNatural, "Main to its natural"),
    ] {
        println!("\n{title}\nfrom\tto\tunit\tsees\tarrives\tpixels\tsent");
        for travel in table.travels(id).filter(|t| t.route == route) {
            let (length, note) = match travel.outcome {
                Outcome::Arrived { length, .. } => (length.to_string(), ""),
                Outcome::Unreliable => ("-".to_string(), "\tnot reliable: the simulation wandered"),
                Outcome::Unreached => ("-".to_string(), "\tnever arrived: to be checked in the game"),
            };
            let via = match travel.via {
                Waypoints::None => "one click",
                Waypoints::Naturals => "through the naturals",
                Waypoints::Centre => "through the centre",
            };
            println!(
                "{}\t{}\t{}\t{}\t{}\t{length}\t{via}{note}",
                clock_of(travel.from),
                clock_of(travel.to),
                replay::data::unit(travel.unit).map_or("?", |d| d.name),
                time(travel.seen()),
                time(travel.arrived())
            );
        }
    }
    0
}
