//! The replay a build order was saved from.
//!
//! Build orders saved before files kept positions only name their replay. When it is still on this computer,
//! where everything went is read from it.

use std::path::{Path, PathBuf};

use buildorder::bo::BoFile;
use replay::build_order::{BuildOrder, PlayerBuild};

use super::scene;
use crate::ui::editor::Overview;

/// Folders inside folders looked into for a replay.
const DEPTH: usize = 6;

/// Where a replay may be.
pub(crate) struct Places<'a> {
    /// The folder of the build order.
    pub beside: Option<&'a Path>,
    /// The files opened lately.
    pub recent: &'a [PathBuf],
    /// The replays folder.
    pub replays: &'a Path,
}

/// Whether a build order comes from a replay and does not say where everything went.
pub(crate) fn lacks_positions(file: &BoFile) -> bool {
    !file.replay.is_empty() && file.tile_map().is_none()
}

/// Gives a build order the positions of its replay. Nothing changes when the replay is not found.
pub(crate) fn restore_positions(file: &mut BoFile, places: &Places<'_>) {
    if !lacks_positions(file) || Path::new(&file.replay).components().count() != 1 {
        return;
    }
    let name = std::ffi::OsString::from(&file.replay);
    let beside = places.beside.map(|dir| dir.join(&name));
    let recent = places.recent.iter().filter(|p| p.file_name() == Some(&name)).cloned();
    let near: Vec<PathBuf> = beside.into_iter().chain(recent).chain([places.replays.join(&name)]).collect();
    if !near.iter().any(|path| restore_from(file, path)) {
        let _ = search(places.replays, DEPTH, &mut |path| path.file_name() == Some(&name) && restore_from(file, path));
    }
}

/// Goes through the files of a folder and of those inside it until `found` says so.
fn search(folder: &Path, depth: usize, found: &mut impl FnMut(&Path) -> bool) -> bool {
    let Ok(entries) = std::fs::read_dir(folder) else { return false };
    let mut folders = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            folders.push(path);
        } else if found(&path) {
            return true;
        }
    }
    depth > 0 && folders.iter().any(|folder| search(folder, depth - 1, found))
}

/// Takes the positions from a replay, if it is the one of the build order: many share their name.
fn restore_from(file: &mut BoFile, path: &Path) -> bool {
    let Ok(bytes) = std::fs::read(path) else { return false };
    let Ok(sections) = replay::container::read_sections(&bytes) else { return false };
    let (Ok(bo), Some(overview)) = (replay::parse(&bytes), Overview::of_replay(&sections)) else { return false };
    let Some(player) = player_of(&bo, file).filter(|_| bo.header.frames == file.length) else { return false };
    let opponent = file.opponent.as_deref().and_then(|o| player_of(&bo, o));
    scene::fill(file, &bo, &overview, player, opponent);
    scene::keep_ground(&overview);
    true
}

/// The player of a replay whose orders are those of a side of the file.
fn player_of(bo: &BuildOrder, side: &BoFile) -> Option<usize> {
    let is_it = |p: &PlayerBuild| p.player.name.trim() == side.player && side.race.is_none_or(|race| race == p.player.race);
    bo.players.iter().position(is_it)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_order_without_positions_takes_them_from_its_replay() {
        let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/corpus");
        let name = "scr121_1v1_zvt_long_knockout.rep";
        let Ok(bytes) = std::fs::read(corpus.join(name)) else {
            eprintln!("no replays in tests/corpus; skipped (see docs/CORPUS.md)");
            return;
        };
        let bo = replay::parse(&bytes).unwrap();
        let mut file = BoFile::from_replay_both(&bo, 0, 1, name);
        let places = Places { beside: None, recent: &[], replays: corpus.parent().unwrap() };
        restore_positions(&mut file, &places);
        assert!(file.tile_map().is_some_and(|m| m.enemy_start.is_some()));
        for (side, player) in [(&file, 0), (file.opponent.as_deref().unwrap(), 1)] {
            let tiles = |tile: Option<_>| usize::from(tile.is_some());
            let kept: usize = side.steps.iter().map(|s| tiles(s.tile)).sum();
            assert_eq!(kept, bo.players[player].events.iter().map(|e| tiles(e.tile)).sum::<usize>());
            for (step, event) in side.steps.iter().zip(&bo.players[player].events) {
                assert_eq!((step.tile, step.rally), (event.tile, event.rally));
            }
        }
        assert_eq!(BoFile::parse(&file.to_text()).unwrap(), file);

        let mut other = BoFile::from_replay(&bo, 0, name);
        other.length = 1;
        restore_positions(&mut other, &places);
        assert!(other.tile_map().is_none(), "another game with the same file name");
    }
}
