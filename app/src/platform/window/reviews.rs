//! The maintainer's tools over a folder of replays or a database copy: which
//! build orders the replays follow, what they suggest correcting, and the help
//! still to write.

use std::fmt::Write as _;

use buildorder::corrections::{Kind, Suggestion};
use buildorder_store::database::Database;
use buildorder_store::{corrections, identify, maintainer};
use windows::Win32::Foundation::HWND;

use super::deferred::{pick_database, replays_root};
use crate::app::with_app;
use crate::document::editing::SuggestTarget;
use crate::platform::dialogs::{self, show_error};
use crate::platform::launch;
use crate::strings as s;

/// Least likeness of a replay to a build order to say it followed it.
const MIN_SCORE: f64 = 0.7;

/// Asks for a database copy and lists its missing help.
pub(super) fn missing_help(hwnd: HWND) {
    const SHOWN: usize = 12;
    let Some(root) = pick_database(hwnd) else { return };
    let mut text = String::new();
    for (lang, ids) in maintainer::missing_help(&root) {
        let _ = writeln!(text, "{lang}: {}", ids.len());
        for id in ids.iter().take(SHOWN) {
            let _ = writeln!(text, "    {id}");
        }
        if ids.len() > SHOWN {
            let _ = writeln!(text, "    … +{}", ids.len() - SHOWN);
        }
    }
    dialogs::inform(hwnd, s::tr().missing_help_title, &text);
}

/// Asks for a replay folder and a database copy, and identifies the replays.
/// The result is written next to them, as a table and as a study.
pub(super) fn identify(hwnd: HWND) {
    let t = s::tr();
    if !dialogs::go_on(hwnd, t.identify_title, t.identify_steps) {
        return;
    }
    let Some(folder) = dialogs::pick_folder(hwnd, &replays_root()) else { return };
    let Some(root) = pick_database(hwnd) else { return };
    let Some(db) = load(&root) else { return };
    let rows = identify::identify(&folder, &db, None, MIN_SCORE);
    let csv = folder.join("identify.csv");
    if std::fs::write(&csv, identify::to_csv(&rows)).is_err() {
        show_error(t.identify_not_written);
        return;
    }
    let study = folder.join(format!("identify.{}", buildorder::study::EXTENSION));
    let saved = std::fs::write(&study, identify::to_study(&rows, t.identify_title, t.identify_unmatched).to_text()).is_ok();
    dialogs::inform(hwnd, t.identify_title, &identify::summary(&rows, t.identify_summary, &csv.display().to_string()));
    if saved {
        with_app(|app| app.open(&study.to_string_lossy()));
    } else {
        launch::open_in_editor(&csv);
    }
}

/// Asks for a replay folder and reviews, one by one, the corrections it
/// suggests for the open line.
pub(super) fn suggest(hwnd: HWND) {
    let t = s::tr();
    let Some(SuggestTarget { root, id, line }) = with_app(crate::app::App::suggest_target).flatten() else { return };
    if !dialogs::go_on(hwnd, t.sug_title, t.sug_steps) {
        return;
    }
    let Some(folder) = dialogs::pick_folder(hwnd, &replays_root()) else { return };
    let Some(db) = load(&root) else { return };
    let found = match corrections::for_line(&folder, &db, &id, &line, MIN_SCORE) {
        Ok(found) => found,
        Err(e) => {
            show_error(&e.to_string());
            return;
        }
    };
    if found.suggestions.is_empty() {
        dialogs::inform(hwnd, t.sug_title, t.sug_none);
        return;
    }
    let mut accepted = Vec::new();
    for (n, suggestion) in found.suggestions.iter().enumerate() {
        let text = format!("{}/{}\n\n{}", n + 1, found.suggestions.len(), question(suggestion, &found.steps));
        match dialogs::ask_or_stop(hwnd, t.sug_title, &text) {
            Some(true) => accepted.push(suggestion.clone()),
            Some(false) => {}
            None => break,
        }
    }
    if !accepted.is_empty() {
        with_app(|app| app.apply_corrections(&accepted, &line));
    }
}

/// A suggestion, the replays it comes from and what accepting it does.
fn question(suggestion: &Suggestion, steps: &[buildorder::bo::Step]) -> String {
    const SHOWN: usize = 8;
    let t = s::tr();
    let mut text = format!("{}\n", s::describe_suggestion(suggestion, steps));
    for r in suggestion.replays.iter().take(SHOWN) {
        let _ = write!(text, "\n    {r}");
    }
    if suggestion.replays.len() > SHOWN {
        let _ = write!(text, "\n    … +{}", suggestion.replays.len() - SHOWN);
    }
    let ask = if matches!(suggestion.kind, Kind::Branch { .. }) { t.sug_branch_note } else { t.sug_ask };
    let _ = write!(text, "\n\n{ask}");
    text
}

/// Loads a database copy, or says why it could not be.
fn load(root: &std::path::Path) -> Option<Database> {
    Database::load(root).map_err(|e| show_error(&e.to_string())).ok()
}
