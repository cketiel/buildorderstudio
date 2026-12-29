//! The command stream matches screp across the whole test corpus.
//!
//! Reference files: `tests/reference/<name>.commands.txt`, written by
//! `scripts/make-reference.ps1`. Each command is compared by frame, player and
//! type, plus the argument (unit, tech or upgrade) for the commands the build
//! order uses.

use replay::commands::{Action, commands, op};
use replay::container::read_sections;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests");
/// screp reports landing (a Build command with the land order) as a virtual type.
const SCREP_LAND: u8 = 0xfe;

#[test]
fn command_streams_match_screp() {
    let Ok(dir) = std::fs::read_dir(format!("{ROOT}/corpus")) else { return };
    let mut files = 0;
    let mut total = 0;
    for entry in dir.flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        let stem = file.trim_end_matches(".rep");
        let Ok(reference) = std::fs::read_to_string(format!("{ROOT}/reference/{stem}.commands.txt")) else {
            continue;
        };
        let data = std::fs::read(entry.path()).unwrap();
        let sections = read_sections(&data).unwrap();
        let mut lines = reference.lines();
        let errors: u32 = lines.next().unwrap().trim_start_matches("errors=").parse().unwrap();

        let mut iter = commands(&sections.commands);
        let mut n = 0;
        for (cmd, line) in (&mut iter).zip(&mut lines) {
            let f: Vec<i64> = line.split('|').map(|x| x.parse().unwrap()).collect();
            let action = cmd.action();
            let ty = if matches!(action, Some(Action::Land { .. })) { SCREP_LAND } else { cmd.op };
            assert_eq!((i64::from(cmd.frame), i64::from(cmd.player), i64::from(ty)), (f[0], f[1], f[2]), "{stem}: command #{n}");
            let arg = match action {
                Some(Action::Build { unit, .. } | Action::Land { unit, .. }) => Some(i64::from(unit.raw())),
                Some(Action::Train(u) | Action::UnitMorph(u) | Action::BuildingMorph(u)) => Some(i64::from(u.raw())),
                Some(Action::Tech(t)) => Some(i64::from(t.raw())),
                Some(Action::Upgrade(u)) => Some(i64::from(u.raw())),
                _ => None,
            };
            if let Some(arg) = arg {
                assert_eq!(arg, f[3], "{stem}: argument of command #{n}");
            }
            n += 1;
        }
        assert!(lines.next().is_none(), "{stem}: screp has more commands than we do ({n})");
        assert_eq!(iter.skipped, errors, "{stem}: skipped blocks");
        files += 1;
        total += n;
    }
    eprintln!("replays: {files}, commands compared: {total}");
}

/// Command counts of the reference replay.
#[test]
fn krasnov_breakdown() {
    let Ok(data) = std::fs::read(format!("{ROOT}/corpus/scr121_1v1_pvp_reference_krasnov.rep")) else { return };
    let s = read_sections(&data).unwrap();
    let mut by_op = [0u32; 256];
    let mut total = 0;
    for c in commands(&s.commands) {
        by_op[c.op as usize] += 1;
        total += 1;
    }
    assert_eq!(total, 3777);
    assert_eq!(by_op[op::BUILD as usize], 53);
    assert_eq!(by_op[op::TRAIN as usize], 292);
}
