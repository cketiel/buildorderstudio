//! What the application asks for once its state is released: menus, dialogs
//! and message boxes run their own message loop, during which the window keeps
//! painting.

use std::path::{Path, PathBuf};

use replay::header::Race;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{ClientToScreen, UpdateWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyMenu, DispatchMessageW, GetMessageW, MSG, PostQuitMessage, TPM_LEFTALIGN, TPM_LEFTBUTTON, TPM_RETURNCMD, TPM_TOPALIGN,
    TrackPopupMenuEx, TranslateMessage,
};

use super::{dpi_scale, proposals, reviews};
use crate::app::{Answer, Deferred, with_app};
use crate::platform::dialogs::{self, FileType};
use crate::services::players::Purpose;
use crate::settings;
use crate::strings as s;
use crate::ui::menu::{self, Command, Menu};

/// Carries out a request, and the one it may lead to (a menu's command).
pub(super) fn run(hwnd: HWND, mut next: Option<Deferred>) {
    while let Some(request) = next.take() {
        next = carry_out(hwnd, request);
    }
}

/// Carries out one request; returns the one a menu's command leads to.
fn carry_out(hwnd: HWND, request: Deferred) -> Option<Deferred> {
    match request {
        Deferred::Menu(m) => return popup(hwnd, m),
        Deferred::OpenDialog => {
            if let Some(path) = dialogs::open_document(hwnd, &replays_root()) {
                with_app(|app| app.open(&path.to_string_lossy()));
            }
        }
        Deferred::PickFolder => {
            if let Some(path) = dialogs::pick_folder(hwnd, &replays_root()) {
                with_app(|app| app.set_folder(path));
            }
        }
        Deferred::Message(title, text) => dialogs::inform(hwnd, &title, &text),
        Deferred::SaveDialog(player) => {
            if let Some((folder, name)) = with_app(|app| app.save_suggestion(player)).flatten()
                && let Some(path) = dialogs::save_build_order(hwnd, &folder, &name)
            {
                with_app(|app| app.save_bo(player, &path));
            }
        }
        Deferred::SaveFileDialog(folder, name) => match dialogs::save_build_order(hwnd, &folder, &name) {
            Some(path) => {
                with_app(|app| app.save_pending(&path));
            }
            None => {
                with_app(|app| app.pending_save = None);
            }
        },
        Deferred::MapSaveDialog(folder, name) => {
            if let Some(path) = dialogs::save_map(hwnd, &folder, &name) {
                with_app(|app| app.download_map(path));
            }
        }
        Deferred::ReplaySaveDialog(game, folder, name) => {
            if let Some(path) = dialogs::save_replay(hwnd, &folder, &name) {
                with_app(|app| app.fetch_game(*game, path, Purpose::Keep));
            }
        }
        Deferred::ConfirmClose(i) => {
            confirm_close(hwnd, i);
        }
        Deferred::StudyNewDialog(race) => new_study(hwnd, race),
        Deferred::StudyOpenDialog => open_study(hwnd),
        Deferred::StudySaveAsDialog => save_study_as(hwnd),
        Deferred::StudyExportDialog => export_study(hwnd),
        Deferred::StudyAddDialog => add_to_study(hwnd),
        Deferred::StudyAddReplayDialog => add_replay_to_study(hwnd),
        Deferred::ProposalExportDialog => proposals::export(hwnd),
        Deferred::ProposalImportDialog => proposals::import(hwnd),
        Deferred::ProposeOfficial => proposals::send_with_github(hwnd),
        Deferred::ProposeWithKey => proposals::send_with_key(hwnd),
        Deferred::GitHubSignIn => {
            proposals::sign_in(hwnd);
        }
        Deferred::MyProposals => proposals::show_mine(hwnd),
        Deferred::MissingHelpDialog => reviews::missing_help(hwnd),
        Deferred::IdentifyDialog => reviews::identify(hwnd),
        Deferred::SuggestDialog => reviews::suggest(hwnd),
        Deferred::RenameIdConfirm(root, old, new) => rename_id(hwnd, &root, &old, &new),
    }
    None
}

/// Folder the explorer shows, where the Open dialogs start.
pub(super) fn replays_root() -> PathBuf {
    with_app(|app| app.explorer.root().to_path_buf()).unwrap_or_default()
}

/// Asks for a copy of the database (a folder with `database.txt`); says so
/// when the folder chosen is not one.
pub(super) fn pick_database(hwnd: HWND) -> Option<PathBuf> {
    let root = dialogs::pick_folder(hwnd, &replays_root())?;
    if root.join(buildorder_store::database::MANIFEST).is_file() {
        Some(root)
    } else {
        dialogs::show_error(s::tr().proposal_not_db);
        None
    }
}

fn new_study(hwnd: HWND, race: Option<Race>) {
    let t = s::tr();
    let name = race.map_or(t.study_untitled, crate::ui::shell::race_name);
    let request = dialogs::Save {
        title: t.study_new_title,
        types: &[FileType { name: t.filter_study, pattern: "*.bos" }],
        extension: "bos",
        folder: &settings::studies_dir(),
        name,
    };
    if let Some(path) = dialogs::save(hwnd, &request) {
        with_app(|app| app.new_study(&path, race));
    }
}

fn open_study(hwnd: HWND) {
    let t = s::tr();
    let request = dialogs::Open {
        title: t.study_open_title,
        button: t.study_open_button,
        types: &[
            FileType { name: t.filter_studies_all, pattern: "*.bos;*.bosz" },
            FileType { name: t.filter_study, pattern: "*.bos" },
            FileType { name: t.filter_study_package, pattern: "*.bosz" },
        ],
        start: &settings::studies_dir(),
    };
    if let Some(path) = dialogs::open(hwnd, &request) {
        with_app(|app| app.open_study(&path));
    }
}

fn save_study_as(hwnd: HWND) {
    let t = s::tr();
    let (folder, name) = with_app(|app| app.study_suggestion()).unwrap_or_default();
    let request = dialogs::Save {
        title: t.study_save_as_title,
        types: &[FileType { name: t.filter_study, pattern: "*.bos" }, FileType { name: t.filter_study_package, pattern: "*.bosz" }],
        extension: "bos",
        folder: &folder,
        name: &name,
    };
    if let Some(path) = dialogs::save(hwnd, &request) {
        with_app(|app| app.study_save_as(&path));
    }
}

fn export_study(hwnd: HWND) {
    let t = s::tr();
    let (_, name) = with_app(|app| app.study_suggestion()).unwrap_or_default();
    let request = dialogs::Save {
        title: t.study_export_title,
        types: &[FileType { name: t.filter_study_package, pattern: "*.bosz" }],
        extension: "bosz",
        folder: &settings::library_dir(),
        name: &name,
    };
    if let Some(path) = dialogs::save(hwnd, &request) {
        with_app(|app| app.study_export(&path));
    }
}

fn add_to_study(hwnd: HWND) {
    let t = s::tr();
    let request = dialogs::Open {
        title: t.study_add_title,
        button: t.study_add_button,
        types: &[FileType { name: t.open_filter_bo, pattern: "*.bo" }],
        start: &settings::build_orders_dir(),
    };
    if let Some(path) = dialogs::open(hwnd, &request) {
        with_app(|app| app.add_file_to_study(&path));
    }
}

fn add_replay_to_study(hwnd: HWND) {
    let t = s::tr();
    let request = dialogs::Open {
        title: t.study_add_replay_title,
        button: t.study_add_button,
        types: &[FileType { name: t.open_filter_replays, pattern: "*.rep" }],
        start: &replays_root(),
    };
    if let Some(path) = dialogs::open(hwnd, &request) {
        with_app(|app| app.study_add_replay(&path));
    }
}

/// Asks before changing an id everywhere in a database copy.
fn rename_id(hwnd: HWND, root: &Path, old: &str, new: &str) {
    let t = s::tr();
    if dialogs::confirm(hwnd, t.rename_title, &crate::i18n::fill(t.rename_confirm, &[&old, &new])) {
        with_app(|app| app.rename_id(root, old, new));
    }
}

/// The app's own unsaved-changes question; waits for the answer while the
/// window keeps running (a modal loop over the window's messages).
fn ask_save(name: &str) -> Answer {
    with_app(|app| {
        app.confirm = None;
        app.show_dialog(crate::ui::dialog::Form::Confirm(name.to_owned()));
    });
    let mut msg = MSG::default();
    loop {
        if let Some(Some(a)) = with_app(|app| app.confirm.take()) {
            return a;
        }
        // SAFETY: a message loop of this thread's windows; `msg` is ours.
        unsafe {
            if !GetMessageW(&raw mut msg, None, 0, 0).as_bool() {
                PostQuitMessage(msg.wParam.0 as i32);
                return Answer::Cancel;
            }
            let _ = TranslateMessage(&raw const msg);
            DispatchMessageW(&raw const msg);
        }
    }
}

/// Asks whether to save a changed build order, then closes its tab.
/// Returns false if the user cancelled (or saving failed).
pub(super) fn confirm_close(hwnd: HWND, i: usize) -> bool {
    let Some(name) = with_app(|app| app.docs.get(i).map(|d| d.file_name.clone())).flatten() else { return true };
    match ask_save(&name) {
        Answer::Cancel => return false,
        Answer::Yes if !save_tab(hwnd, i) => return false,
        Answer::Yes | Answer::No => {}
    }
    with_app(|app| app.close_tab(i));
    true
}

/// Saves the build order of a tab, asking where if it has no file yet.
/// Returns false if the user cancelled or it could not be saved.
fn save_tab(hwnd: HWND, i: usize) -> bool {
    with_app(|app| app.activate(i));
    let saved_at = with_app(|app| app.docs.get(i).map(|d| d.path.clone())).flatten().filter(|p| !p.as_os_str().is_empty());
    let path = saved_at.or_else(|| {
        let (folder, name) = with_app(|app| app.save_suggestion(0)).flatten()?;
        dialogs::save_build_order(hwnd, &folder, &name)
    });
    let Some(path) = path else { return false };
    with_app(|app| app.save_bo(0, &path));
    with_app(|app| app.docs.get(i).is_some_and(|d| d.dirty)) == Some(false)
}

/// Opens a menu of the menu bar below its title and runs the chosen command.
fn popup(hwnd: HWND, m: Menu) -> Option<Deferred> {
    let (hmenu, (x, y)) = with_app(|app| {
        app.menu_open = Some(m);
        app.invalidate();
        (menu::build(m, &app.menu_state()), app.menu_anchor(m))
    })?;
    let scale = dpi_scale(hwnd);
    let mut at = POINT { x: (x * scale).round() as i32, y: (y * scale).round() as i32 };
    let flags = TPM_RETURNCMD | TPM_LEFTALIGN | TPM_TOPALIGN | TPM_LEFTBUTTON;
    // SAFETY: `hwnd` is our window, and the menu was just built: it is used
    // here and destroyed once.
    let id = unsafe {
        // Paint the highlighted title before the menu takes over.
        let _ = UpdateWindow(hwnd);
        let _ = ClientToScreen(hwnd, &raw mut at);
        let id = TrackPopupMenuEx(hmenu, flags.0, at.x, at.y, hwnd, None).0 as u32;
        let _ = DestroyMenu(hmenu);
        id
    };
    with_app(|app| {
        app.menu_open = None;
        app.update_hover();
        app.invalidate();
    });
    let command = Command::from_id(id)?;
    with_app(|app| app.command(command)).flatten()
}
