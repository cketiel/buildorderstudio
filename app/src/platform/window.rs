//! Win32 window: class registration, creation and the window procedure.

use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{ClientToScreen, CreateSolidBrush, ScreenToClient, UpdateWindow, ValidateRect};

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_F10, VK_SHIFT};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    DragAcceptFiles, DragFinish, DragQueryFileW, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST,
    FOS_PICKFOLDERS, FileOpenDialog, FileSaveDialog, HDROP, IFileOpenDialog, IFileSaveDialog, IShellItem, SHCreateItemFromParsingName,
    SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::app::Answer;
use windows::core::{HSTRING, PCWSTR, Result, w};

use crate::app::{Deferred, NOTICE_TIMER, with_app};
use crate::settings;
use crate::strings as s;
use crate::ui::menu::{self, Command, Menu};
use crate::ui::shell::Hit;
use crate::ui::theme;
use crate::ui::view::Hover;

/// Sent when the pointer leaves the window (requested with `TrackMouseEvent`).
/// Not exported by the `windows` crate features this project enables.
const WM_MOUSELEAVE: u32 = 0x02a3;
/// `WM_ACTIVATE` code of a window that loses the focus.
const WA_INACTIVE: usize = 0;
/// Initial client size, in logical pixels.
const INITIAL_SIZE: (i32, i32) = (1280, 860);
/// Minimum window size, in logical pixels.
const MIN_SIZE: (i32, i32) = (760, 420);
/// Resource ID of the application icon (see `build.rs`).
const ICON_ID: u16 = 1;

/// Registers the window class and creates the main window, hidden.
pub fn create() -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = w!("BuildOrderStudioWindow");
        let icon = PCWSTR(ICON_ID as usize as *const u16);
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            // Double clicks open files from the explorer.
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            // Dark background until Direct2D draws the first frame (no white flash).
            hbrBackground: CreateSolidBrush(COLORREF(theme::colorref(theme::BG))),
            hIcon: LoadIconW(Some(instance.into()), icon).unwrap_or_default(),
            // Small icon (title bar) at its exact size, not scaled down from the large one.
            hIconSm: LoadImageW(
                Some(instance.into()),
                icon,
                IMAGE_ICON,
                GetSystemMetrics(SM_CXSMICON),
                GetSystemMetrics(SM_CYSMICON),
                LR_DEFAULTCOLOR,
            )
            .map(|h| HICON(h.0))
            .unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let hwnd = CreateWindowExW(
            WS_EX_ACCEPTFILES,
            class,
            &HSTRING::from(s::APP_NAME),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            INITIAL_SIZE.0,
            INITIAL_SIZE.1,
            None,
            None,
            Some(instance.into()),
            None,
        )?;

        // Initial size for the monitor's DPI.
        let dpi = GetDpiForWindow(hwnd).max(96) as i32;
        let scale = |v: i32| v * dpi / 96;
        let _ = SetWindowPos(hwnd, None, 0, 0, scale(INITIAL_SIZE.0), scale(INITIAL_SIZE.1), SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);

        // Dark title bar, matching the header.
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as *const _, 4);
        let caption = theme::colorref(theme::PANEL);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_CAPTION_COLOR, &caption as *const _ as *const _, 4);
        DragAcceptFiles(hwnd, true);
        Ok(hwnd)
    }
}

/// Runs the message loop until the window closes; returns the exit code.
pub fn run_message_loop() -> i32 {
    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    msg.wParam.0 as i32
}

/// Shows an error message box.
pub fn show_error(text: &str) {
    unsafe {
        MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(s::APP_NAME), MB_ICONERROR);
    }
}

/// Shows the Windows file dialog: to open a replay (its button says it opens
/// it in the viewer) or, with `folder`, to choose the replays folder.
/// Returns the chosen path.
///
/// It must be called without `App` borrowed: the dialog runs its own message
/// loop, and the main window keeps receiving `WM_PAINT` while it is open.
fn file_dialog(hwnd: HWND, folder: bool, start: &Path) -> Option<PathBuf> {
    let t = s::tr();
    unsafe {
        let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let options = dlg.GetOptions().ok()? | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;
        // Kept alive until the dialog closes: the filter specs point into them.
        let names = [t.open_filter_known, t.open_filter_replays, t.open_filter_bo, t.open_filter_all].map(HSTRING::from);
        let patterns = ["*.rep;*.bo", "*.rep", "*.bo", "*.*"].map(HSTRING::from);
        if folder {
            dlg.SetOptions(options | FOS_PICKFOLDERS).ok()?;
            let _ = dlg.SetTitle(&HSTRING::from(t.folder_title));
            let _ = dlg.SetOkButtonLabel(&HSTRING::from(t.folder_button));
        } else {
            let specs: Vec<COMDLG_FILTERSPEC> = names
                .iter()
                .zip(&patterns)
                .map(|(n, p)| COMDLG_FILTERSPEC { pszName: PCWSTR(n.as_ptr()), pszSpec: PCWSTR(p.as_ptr()) })
                .collect();
            let _ = dlg.SetFileTypes(&specs);
            dlg.SetOptions(options | FOS_FILEMUSTEXIST).ok()?;
            let _ = dlg.SetTitle(&HSTRING::from(t.open_title));
            let _ = dlg.SetOkButtonLabel(&HSTRING::from(t.open_button));
        }
        // The replays folder the first time; afterwards Windows remembers the
        // last folder used. The folder picker always starts at the current one.
        let start = if start.is_dir() { start } else { start.parent().unwrap_or(start) };
        if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(start.as_os_str()), None) {
            let _ = if folder { dlg.SetFolder(&item) } else { dlg.SetDefaultFolder(&item) };
        }
        dlg.Show(Some(hwnd)).ok()?;
        let name = dlg.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = name.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(name.0 as *const _));
        path
    }
}

/// Shows the Windows Open dialog with its own title, button and file types
/// (name and pattern). Like [`file_dialog`], without `App` borrowed.
fn open_dialog_for(hwnd: HWND, title: &str, button: &str, types: &[(&str, &str)], start: &Path) -> Option<PathBuf> {
    unsafe {
        let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let options = dlg.GetOptions().ok()? | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_FILEMUSTEXIST;
        let names: Vec<HSTRING> = types.iter().map(|(n, _)| HSTRING::from(*n)).collect();
        let patterns: Vec<HSTRING> = types.iter().map(|(_, p)| HSTRING::from(*p)).collect();
        let specs: Vec<COMDLG_FILTERSPEC> = names
            .iter()
            .zip(&patterns)
            .map(|(n, p)| COMDLG_FILTERSPEC { pszName: PCWSTR(n.as_ptr()), pszSpec: PCWSTR(p.as_ptr()) })
            .collect();
        let _ = dlg.SetFileTypes(&specs);
        dlg.SetOptions(options).ok()?;
        let _ = dlg.SetTitle(&HSTRING::from(title));
        let _ = dlg.SetOkButtonLabel(&HSTRING::from(button));
        let _ = std::fs::create_dir_all(start);
        if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(start.as_os_str()), None) {
            let _ = dlg.SetDefaultFolder(&item);
        }
        dlg.Show(Some(hwnd)).ok()?;
        let name = dlg.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = name.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(name.0 as *const _));
        path
    }
}

/// Shows the Windows Save dialog with its own title and file types; the
/// first type's extension is the default.
fn save_dialog_for(hwnd: HWND, title: &str, types: &[(&str, &str)], ext: &str, folder: &Path, name: &str) -> Option<PathBuf> {
    let t = s::tr();
    unsafe {
        let dlg: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let options = dlg.GetOptions().ok()? | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_OVERWRITEPROMPT;
        dlg.SetOptions(options).ok()?;
        let names: Vec<HSTRING> = types.iter().map(|(n, _)| HSTRING::from(*n)).collect();
        let patterns: Vec<HSTRING> = types.iter().map(|(_, p)| HSTRING::from(*p)).collect();
        let specs: Vec<COMDLG_FILTERSPEC> = names
            .iter()
            .zip(&patterns)
            .map(|(n, p)| COMDLG_FILTERSPEC { pszName: PCWSTR(n.as_ptr()), pszSpec: PCWSTR(p.as_ptr()) })
            .collect();
        let _ = dlg.SetFileTypes(&specs);
        let _ = dlg.SetDefaultExtension(&HSTRING::from(ext));
        let _ = dlg.SetTitle(&HSTRING::from(title));
        let _ = dlg.SetOkButtonLabel(&HSTRING::from(t.save_button));
        let _ = dlg.SetFileName(&HSTRING::from(name));
        let _ = std::fs::create_dir_all(folder);
        if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(folder.as_os_str()), None) {
            let _ = dlg.SetFolder(&item);
        }
        dlg.Show(Some(hwnd)).ok()?;
        let name = dlg.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = name.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(name.0 as *const _));
        path
    }
}

/// Shows the Windows Save dialog for a build order, starting in `folder`
/// with the file name `name`. Returns the chosen path. Like [`file_dialog`],
/// it must be called without `App` borrowed.
fn save_dialog(hwnd: HWND, folder: &Path, name: &str) -> Option<PathBuf> {
    let t = s::tr();
    unsafe {
        let dlg: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let options = dlg.GetOptions().ok()? | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_OVERWRITEPROMPT;
        dlg.SetOptions(options).ok()?;
        let (fname, fspec) = (HSTRING::from(t.open_filter_bo), HSTRING::from("*.bo"));
        let _ = dlg.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(fname.as_ptr()), pszSpec: PCWSTR(fspec.as_ptr()) }]);
        let _ = dlg.SetDefaultExtension(&HSTRING::from(buildorder::bo::EXTENSION));
        let _ = dlg.SetTitle(&HSTRING::from(t.save_title));
        let _ = dlg.SetOkButtonLabel(&HSTRING::from(t.save_button));
        let _ = dlg.SetFileName(&HSTRING::from(name));
        // The library's folder may not exist yet: the dialog needs it to show it.
        let _ = std::fs::create_dir_all(folder);
        if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(folder.as_os_str()), None) {
            let _ = dlg.SetFolder(&item);
        }
        dlg.Show(Some(hwnd)).ok()?;
        let name = dlg.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = name.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(name.0 as *const _));
        path
    }
}

/// The library folder, where exported studies are offered by default.
fn known_documents() -> PathBuf {
    settings::library_dir()
}

/// Physical pixels per logical pixel for a window.
fn dpi_scale(hwnd: HWND) -> f32 {
    unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.0
}

/// Signed low and high words of an `LPARAM` (pointer coordinates).
fn lparam_point(lparam: LPARAM) -> (i32, i32) {
    let x = (lparam.0 & 0xffff) as u16 as i16 as i32;
    let y = ((lparam.0 >> 16) & 0xffff) as u16 as i16 as i32;
    (x, y)
}

/// Client coordinates of a mouse message, in logical pixels.
fn mouse_pos(hwnd: HWND, lparam: LPARAM) -> (f32, f32) {
    let (x, y) = lparam_point(lparam);
    let s = dpi_scale(hwnd);
    (x as f32 / s, y as f32 / s)
}

fn ctrl_down() -> bool {
    unsafe { GetKeyState(VK_CONTROL.0 as i32) < 0 }
}

fn shift_down() -> bool {
    unsafe { GetKeyState(VK_SHIFT.0 as i32) < 0 }
}

/// Carries out what the application asked for once its state is released:
/// menus, dialogs and message boxes run their own message loop, during which
/// the window keeps painting.
fn run_deferred(hwnd: HWND, mut next: Option<Deferred>) {
    while let Some(d) = next.take() {
        next = match d {
            Deferred::OpenDialog => {
                let start = with_app(|app| app.explorer.root().to_path_buf()).unwrap_or_default();
                if let Some(path) = file_dialog(hwnd, false, &start) {
                    with_app(|app| app.open(&path.to_string_lossy()));
                }
                None
            }
            Deferred::PickFolder => {
                let start = with_app(|app| app.explorer.root().to_path_buf()).unwrap_or_default();
                if let Some(path) = file_dialog(hwnd, true, &start) {
                    with_app(|app| app.set_folder(path));
                }
                None
            }
            Deferred::Message(title, text) => {
                unsafe {
                    MessageBoxW(Some(hwnd), &HSTRING::from(text), &HSTRING::from(title), MB_ICONINFORMATION);
                }
                None
            }
            Deferred::SaveDialog(player) => {
                if let Some((folder, name)) = with_app(|app| app.save_suggestion(player)).flatten()
                    && let Some(path) = save_dialog(hwnd, &folder, &name)
                {
                    with_app(|app| app.save_bo(player, &path));
                }
                None
            }
            Deferred::ConfirmClose(i) => {
                confirm_close(hwnd, i);
                None
            }
            Deferred::Menu(m) => popup(hwnd, m),
            Deferred::StudyNewDialog(race) => {
                let t = s::tr();
                let name = race.map_or(t.study_untitled.to_owned(), |r| crate::ui::shell::race_name(r).to_owned());
                if let Some(path) =
                    save_dialog_for(hwnd, t.study_new_title, &[(t.filter_study, "*.bos")], "bos", &settings::studies_dir(), &name)
                {
                    with_app(|app| app.new_study(&path, race));
                }
                None
            }
            Deferred::StudyOpenDialog => {
                let t = s::tr();
                let types = [(t.filter_studies_all, "*.bos;*.bosz"), (t.filter_study, "*.bos"), (t.filter_study_package, "*.bosz")];
                if let Some(path) = open_dialog_for(hwnd, t.study_open_title, t.study_open_button, &types, &settings::studies_dir()) {
                    with_app(|app| app.open_study(&path));
                }
                None
            }
            Deferred::StudySaveAsDialog => {
                let t = s::tr();
                let (folder, name) = with_app(|app| app.study_suggestion()).unwrap_or_default();
                let types = [(t.filter_study, "*.bos"), (t.filter_study_package, "*.bosz")];
                if let Some(path) = save_dialog_for(hwnd, t.study_save_as_title, &types, "bos", &folder, &name) {
                    with_app(|app| app.study_save_as(&path));
                }
                None
            }
            Deferred::StudyExportDialog => {
                let t = s::tr();
                let (_, name) = with_app(|app| app.study_suggestion()).unwrap_or_default();
                let folder = known_documents();
                if let Some(path) =
                    save_dialog_for(hwnd, t.study_export_title, &[(t.filter_study_package, "*.bosz")], "bosz", &folder, &name)
                {
                    with_app(|app| app.study_export(&path));
                }
                None
            }
            Deferred::StudyAddReplayDialog => {
                let t = s::tr();
                let start = with_app(|app| app.explorer.root().to_path_buf()).unwrap_or_default();
                if let Some(path) =
                    open_dialog_for(hwnd, t.study_add_replay_title, t.study_add_button, &[(t.open_filter_replays, "*.rep")], &start)
                {
                    with_app(|app| app.study_add_replay(&path));
                }
                None
            }
            Deferred::SaveFileDialog(folder, name) => {
                match save_dialog(hwnd, &folder, &name) {
                    Some(path) => with_app(|app| app.save_pending(&path)),
                    None => with_app(|app| app.pending_save = None),
                };
                None
            }
            Deferred::ProposalExportDialog => {
                let t = s::tr();
                let Some(path) = with_app(|app| app.bo_doc().map(|d| d.path.clone())).flatten() else { return };
                let name = buildorder::proposal::default_contributor();
                let file =
                    format!("{}-{}-{}.bop", name, path.file_stem().unwrap_or_default().to_string_lossy(), buildorder::proposal::today());
                if let Some(out) =
                    save_dialog_for(hwnd, t.proposal_export_title, &[(t.proposal_filter, "*.bop")], "bop", &known_documents(), &file)
                {
                    let text = match buildorder::proposal::export_build_order(&path, &out, &name) {
                        Ok(n) => crate::i18n::fill(t.proposal_exported, &[&n]),
                        Err(e) => e,
                    };
                    with_app(|app| app.set_notice(text));
                }
                None
            }
            Deferred::ProposalImportDialog => {
                let t = s::tr();
                let Some(file) = open_dialog_for(
                    hwnd,
                    t.proposal_import_title,
                    t.proposal_import_button,
                    &[(t.proposal_filter, "*.bop")],
                    &known_documents(),
                ) else {
                    return;
                };
                let proposal =
                    match std::fs::read(&file).map_err(|e| e.to_string()).and_then(|b| buildorder::proposal::Proposal::from_bytes(&b)) {
                        Ok(p) => p,
                        Err(e) => {
                            show_error(&e);
                            return;
                        }
                    };
                let Some(root) = pick_database(hwnd) else { return };
                let text = format!("{}\n\n{}", buildorder::proposal::describe(&proposal, &root), t.proposal_confirm);
                let answer = unsafe {
                    MessageBoxW(Some(hwnd), &HSTRING::from(text), &HSTRING::from(t.proposal_import_title), MB_OKCANCEL | MB_ICONQUESTION)
                };
                if answer == IDOK {
                    let note = match proposal.apply(&root) {
                        Ok(()) => t.proposal_imported.to_owned(),
                        Err(e) => e.to_string(),
                    };
                    with_app(|app| app.set_notice(note));
                }
                None
            }
            Deferred::MissingHelpDialog => {
                let t = s::tr();
                let Some(root) = pick_database(hwnd) else { return };
                let mut text = String::new();
                for (lang, ids) in buildorder::maintainer::missing_help(&root) {
                    text += &format!("{lang}: {}\n", ids.len());
                    for id in ids.iter().take(12) {
                        text += &format!("    {id}\n");
                    }
                    if ids.len() > 12 {
                        text += &format!("    … +{}\n", ids.len() - 12);
                    }
                }
                unsafe {
                    MessageBoxW(Some(hwnd), &HSTRING::from(text), &HSTRING::from(t.missing_help_title), MB_ICONINFORMATION);
                }
                None
            }
            Deferred::IdentifyDialog => {
                let t = s::tr();
                let start = with_app(|app| app.explorer.root().to_path_buf()).unwrap_or_default();
                let go = unsafe {
                    MessageBoxW(
                        Some(hwnd),
                        &HSTRING::from(t.identify_steps),
                        &HSTRING::from(t.identify_title),
                        MB_OKCANCEL | MB_ICONINFORMATION,
                    )
                };
                if go != IDOK {
                    return;
                }
                let Some(folder) = file_dialog(hwnd, true, &start) else { return };
                let Some(root) = pick_database(hwnd) else { return };
                let db = match buildorder::database::Database::load(&root) {
                    Ok(db) => db,
                    Err(e) => {
                        show_error(&format!("{e:?}"));
                        return;
                    }
                };
                let rows = buildorder::identify::identify(&folder, &db, None, 0.7);
                let csv = folder.join("identify.csv");
                if std::fs::write(&csv, buildorder::identify::to_csv(&rows)).is_err() {
                    show_error(t.identify_not_written);
                    return;
                }
                let study = folder.join(format!("identify.{}", buildorder::study::EXTENSION));
                let saved =
                    std::fs::write(&study, buildorder::identify::to_study(&rows, t.identify_title, t.identify_unmatched).to_text()).is_ok();
                let text = buildorder::identify::summary(&rows, t.identify_summary, &csv.display().to_string());
                unsafe {
                    MessageBoxW(Some(hwnd), &HSTRING::from(text), &HSTRING::from(t.identify_title), MB_ICONINFORMATION);
                }
                if saved {
                    with_app(|app| app.open(&study.to_string_lossy()));
                } else {
                    crate::app::open_in_editor(&csv);
                }
                None
            }
            Deferred::SuggestDialog => {
                let t = s::tr();
                let Some((root, id, line)) = with_app(|app| app.suggest_target()).flatten() else { return };
                let start = with_app(|app| app.explorer.root().to_path_buf()).unwrap_or_default();
                let go = unsafe {
                    MessageBoxW(Some(hwnd), &HSTRING::from(t.sug_steps), &HSTRING::from(t.sug_title), MB_OKCANCEL | MB_ICONINFORMATION)
                };
                if go != IDOK {
                    return;
                }
                let Some(folder) = file_dialog(hwnd, true, &start) else { return };
                let db = match buildorder::database::Database::load(&root) {
                    Ok(db) => db,
                    Err(e) => {
                        show_error(&format!("{e:?}"));
                        return;
                    }
                };
                let (steps, found) = match buildorder::corrections::for_line(&folder, &db, &id, &line, 0.7) {
                    Ok(r) => r,
                    Err(e) => {
                        show_error(&e);
                        return;
                    }
                };
                if found.is_empty() {
                    unsafe {
                        MessageBoxW(Some(hwnd), &HSTRING::from(t.sug_none), &HSTRING::from(t.sug_title), MB_ICONINFORMATION);
                    }
                    return;
                }
                let mut accepted = Vec::new();
                for (n, sug) in found.iter().enumerate() {
                    let mut text = format!("{}/{}\n\n{}\n", n + 1, found.len(), crate::strings::describe_suggestion(sug, &steps));
                    for r in sug.replays.iter().take(8) {
                        text += &format!("\n    {r}");
                    }
                    if sug.replays.len() > 8 {
                        text += &format!("\n    … +{}", sug.replays.len() - 8);
                    }
                    let ask = if matches!(sug.kind, buildorder::corrections::Kind::Branch { .. }) { t.sug_branch_note } else { t.sug_ask };
                    text += &format!("\n\n{ask}");
                    let answer = unsafe {
                        MessageBoxW(Some(hwnd), &HSTRING::from(text), &HSTRING::from(t.sug_title), MB_YESNOCANCEL | MB_ICONQUESTION)
                    };
                    if answer == IDCANCEL {
                        break;
                    }
                    if answer == IDYES {
                        accepted.push(sug.clone());
                    }
                }
                if !accepted.is_empty() {
                    with_app(|app| app.apply_corrections(&accepted, &line));
                }
                None
            }
            Deferred::MyProposals => {
                let t = s::tr();
                if crate::services::github::saved_token().is_none()
                    && let Some(code) = crate::services::github::saved_secret(crate::services::keys::TARGET)
                {
                    let text = match crate::services::keys::proposals(&code) {
                        Ok((name, list)) => {
                            let mut text = crate::i18n::fill(t.my_proposals_head, &[&name, &list.len()]);
                            for (number, title, state) in &list {
                                let state = match state {
                                    crate::services::github::State::Open => t.proposal_open,
                                    crate::services::github::State::Merged => t.proposal_merged,
                                    crate::services::github::State::Closed => t.proposal_closed,
                                };
                                text += &format!("\n\n#{number} {title} — {state}");
                            }
                            text
                        }
                        Err(e) => e,
                    };
                    unsafe {
                        MessageBoxW(Some(hwnd), &HSTRING::from(text), &HSTRING::from(t.key_title), MB_ICONINFORMATION);
                    }
                    return;
                }
                let Some(token) = crate::services::github::saved_token().or_else(|| github_sign_in(hwnd)) else { return };
                let (user, list) = match crate::services::github::proposals(&token, crate::services::official::REPO) {
                    Ok(r) => r,
                    Err(e) => {
                        if e.contains("sign in again") {
                            crate::services::github::forget_token();
                        }
                        show_error(&e);
                        return;
                    }
                };
                let mut text = crate::i18n::fill(t.my_proposals_head, &[&user, &list.len()]);
                for p in list.iter().take(15) {
                    let state = match p.state {
                        crate::services::github::State::Open => t.proposal_open,
                        crate::services::github::State::Merged => t.proposal_merged,
                        crate::services::github::State::Closed => t.proposal_closed,
                    };
                    text += &format!("\n\n#{} {} — {state}", p.number, p.title);
                    if !p.answer.is_empty() {
                        let short: String = p.answer.chars().take(200).collect();
                        text += &format!("\n    “{short}”");
                    }
                }
                text += &format!("\n\n{}", t.my_proposals_open);
                let answer = unsafe {
                    MessageBoxW(
                        Some(hwnd),
                        &HSTRING::from(text),
                        &HSTRING::from(t.cmd_my_proposals.replace('&', "").trim_end_matches('…')),
                        MB_YESNO | MB_ICONINFORMATION,
                    )
                };
                if answer == IDYES {
                    crate::app::open_url(&format!(
                        "https://github.com/{}/pulls?q=is%3Apr+author%3A{user}",
                        crate::services::official::REPO
                    ));
                }
                None
            }
            Deferred::ProposeWithKey => {
                let t = s::tr();
                let Some((proposal, root)) = official_proposal() else { return };
                let Some(code) = key_code(hwnd) else { return };
                let (title, _) = crate::services::github::describe(&proposal);
                let text = crate::i18n::fill(t.propose_key_confirm, &[&title, &buildorder::proposal::describe(&proposal, &root)]);
                let answer =
                    unsafe { MessageBoxW(Some(hwnd), &HSTRING::from(text), &HSTRING::from(t.key_title), MB_OKCANCEL | MB_ICONQUESTION) };
                if answer != IDOK {
                    return;
                }
                match crate::services::keys::propose(&code, &proposal) {
                    Ok(url) => {
                        crate::app::open_url(&url);
                        with_app(|app| app.set_notice(crate::i18n::fill(t.propose_sent, &[&url])));
                    }
                    Err(e) => {
                        if e.starts_with("403") {
                            crate::services::github::forget_secret(crate::services::keys::TARGET);
                        }
                        show_error(&e);
                    }
                }
                None
            }
            Deferred::GitHubSignIn => {
                github_sign_in(hwnd);
                None
            }
            Deferred::ProposeOfficial => {
                let t = s::tr();
                let Some((mut proposal, root)) = official_proposal() else { return };
                let Some(token) = crate::services::github::saved_token().or_else(|| github_sign_in(hwnd)) else { return };
                if let Ok(login) = crate::services::github::login(&token) {
                    proposal.contributor = login;
                }
                let (title, body) = crate::services::github::describe(&proposal);
                let text = crate::i18n::fill(t.propose_confirm, &[&title, &buildorder::proposal::describe(&proposal, &root)]);
                let answer = unsafe {
                    MessageBoxW(Some(hwnd), &HSTRING::from(text), &HSTRING::from(t.propose_title), MB_OKCANCEL | MB_ICONQUESTION)
                };
                if answer != IDOK {
                    return;
                }
                let mut choose = |path: &str, mine: &[&str], theirs: &[&str]| {
                    let text = crate::i18n::fill(t.propose_conflict, &[&path, &mine.join("\n"), &theirs.join("\n")]);
                    unsafe {
                        MessageBoxW(Some(hwnd), &HSTRING::from(text), &HSTRING::from(t.propose_title), MB_YESNO | MB_ICONQUESTION) == IDYES
                    }
                };
                match crate::services::github::propose(&token, crate::services::official::REPO, &proposal, &title, &body, &mut choose) {
                    Ok(url) => {
                        crate::app::open_url(&url);
                        with_app(|app| app.set_notice(crate::i18n::fill(t.propose_sent, &[&url])));
                    }
                    Err(e) => {
                        if e.contains("sign in again") {
                            crate::services::github::forget_token();
                        }
                        show_error(&e);
                    }
                }
                None
            }
            Deferred::RenameIdConfirm(root, old, new) => {
                let t = s::tr();
                let text = crate::i18n::fill(t.rename_confirm, &[&old, &new]);
                let answer =
                    unsafe { MessageBoxW(Some(hwnd), &HSTRING::from(text), &HSTRING::from(t.rename_title), MB_OKCANCEL | MB_ICONQUESTION) };
                if answer == IDOK {
                    with_app(|app| app.rename_id(&root, &old, &new));
                }
                None
            }
            Deferred::StudyAddDialog => {
                let t = s::tr();
                if let Some(path) = open_dialog_for(
                    hwnd,
                    t.study_add_title,
                    t.study_add_button,
                    &[(t.open_filter_bo, "*.bo")],
                    &settings::build_orders_dir(),
                ) {
                    with_app(|app| app.add_file_to_study(&path));
                }
                None
            }
        };
    }
}

/// Asks for a copy of the database (a folder with `database.txt`); says so
/// when the folder chosen is not one.
/// Signs in to GitHub: shows the code (also copied), opens the page where it
/// is typed and waits for the approval. Returns the token, kept for next time.
fn github_sign_in(hwnd: HWND) -> Option<String> {
    let t = s::tr();
    let code = match crate::services::github::start() {
        Ok(c) => c,
        Err(e) => {
            show_error(&e);
            return None;
        }
    };
    crate::ui::editor::set_clipboard(&code.user_code);
    crate::app::open_url(&code.verification_uri);
    let mut text = crate::i18n::fill(t.github_code, &[&code.user_code, &code.verification_uri]);
    loop {
        let answer = unsafe {
            MessageBoxW(Some(hwnd), &HSTRING::from(text.as_str()), &HSTRING::from(t.github_title), MB_OKCANCEL | MB_ICONINFORMATION)
        };
        if answer != IDOK {
            return None;
        }
        match crate::services::github::wait(&code, 3) {
            crate::services::github::Poll::Token(token) => {
                if let Err(e) = crate::services::github::save_token(&token) {
                    show_error(&e);
                }
                let who = crate::services::github::login(&token).unwrap_or_default();
                with_app(|app| app.set_notice(crate::i18n::fill(t.github_signed_in, &[&who])));
                return Some(token);
            }
            crate::services::github::Poll::Pending => {
                text = crate::i18n::fill(t.github_waiting, &[&code.user_code, &code.verification_uri])
            }
            crate::services::github::Poll::Failed(e) => {
                show_error(&e);
                return None;
            }
        }
    }
}

/// The open build order as a proposal to the official database, after
/// checking it is saved and in a copy of Build Order Base. Also returns the copy.
fn official_proposal() -> Option<(buildorder::proposal::Proposal, PathBuf)> {
    let t = s::tr();
    let (path, dirty) = with_app(|app| app.bo_doc().map(|d| (d.path.clone(), d.dirty))).flatten()?;
    if dirty {
        show_error(t.rename_save_first);
        return None;
    }
    let Some(root) = buildorder::proposal::database_root(&path) else {
        show_error(t.help_needs_copy);
        return None;
    };
    let official = std::fs::read_to_string(root.join("database.txt"))
        .ok()
        .and_then(|x| buildorder::database::Manifest::parse(&x).ok())
        .is_some_and(|m| m.id == "buildorderbase");
    if !official {
        show_error(t.propose_not_official);
        return None;
    }
    match buildorder::proposal::build_order_proposal(&path, &buildorder::proposal::default_contributor()) {
        Ok(p) => Some((p, root)),
        Err(e) => {
            show_error(&e);
            None
        }
    }
}

/// The saved key, or one copied now from the maintainer's message.
fn key_code(hwnd: HWND) -> Option<String> {
    let t = s::tr();
    if let Some(code) = crate::services::github::saved_secret(crate::services::keys::TARGET) {
        return Some(code);
    }
    loop {
        let answer =
            unsafe { MessageBoxW(Some(hwnd), &HSTRING::from(t.key_paste), &HSTRING::from(t.key_title), MB_OKCANCEL | MB_ICONINFORMATION) };
        if answer != IDOK {
            return None;
        }
        let code = crate::ui::editor::get_clipboard().unwrap_or_default();
        if crate::services::keys::split(&code).is_some() {
            let code = code.trim().to_owned();
            if let Err(e) = crate::services::github::save_secret(crate::services::keys::TARGET, &code) {
                show_error(&e);
            }
            return Some(code);
        }
        show_error(t.key_bad);
    }
}

fn pick_database(hwnd: HWND) -> Option<PathBuf> {
    let start = with_app(|app| app.explorer.root().to_path_buf()).unwrap_or_default();
    let root = file_dialog(hwnd, true, &start)?;
    if root.join("database.txt").is_file() {
        Some(root)
    } else {
        show_error(s::tr().proposal_not_db);
        None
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
        unsafe {
            if !GetMessageW(&mut msg, None, 0, 0).as_bool() {
                PostQuitMessage(msg.wParam.0 as i32);
                return Answer::Cancel;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Asks whether to save a changed build order, then closes its tab.
/// Returns false if the user cancelled (or saving failed).
fn confirm_close(hwnd: HWND, i: usize) -> bool {
    let Some(name) = with_app(|app| app.docs.get(i).map(|d| d.file_name.clone())).flatten() else { return true };
    let answer = ask_save(&name);
    if answer == Answer::Cancel {
        return false;
    }
    if answer == Answer::Yes {
        with_app(|app| app.activate(i));
        let target = with_app(|app| {
            let d = app.docs.get(i)?;
            Some(if d.path.as_os_str().is_empty() { None } else { Some(d.path.clone()) })
        })
        .flatten();
        let path = match target {
            Some(Some(p)) => p,
            _ => {
                let Some((folder, name)) = with_app(|app| app.save_suggestion(0)).flatten() else { return false };
                let Some(p) = save_dialog(hwnd, &folder, &name) else { return false };
                p
            }
        };
        with_app(|app| app.save_bo(0, &path));
        if with_app(|app| app.docs.get(i).is_some_and(|d| d.dirty)) != Some(false) {
            return false;
        }
    }
    with_app(|app| app.close_tab(i));
    true
}

/// Opens a menu of the menu bar below its title and runs the chosen command.
fn popup(hwnd: HWND, m: Menu) -> Option<Deferred> {
    let (hmenu, (x, y)) = with_app(|app| {
        app.menu_open = Some(m);
        app.invalidate();
        (menu::build(m, &app.menu_state()), app.menu_anchor(m))
    })?;
    unsafe {
        // Paint the highlighted title before the menu takes over.
        let _ = UpdateWindow(hwnd);
        let scale = dpi_scale(hwnd);
        let mut pt = POINT { x: (x * scale).round() as i32, y: (y * scale).round() as i32 };
        let _ = ClientToScreen(hwnd, &mut pt);
        let flags = TPM_RETURNCMD | TPM_LEFTALIGN | TPM_TOPALIGN | TPM_LEFTBUTTON;
        let id = TrackPopupMenuEx(hmenu, flags.0, pt.x, pt.y, hwnd, None).0 as u32;
        let _ = DestroyMenu(hmenu);
        with_app(|app| {
            app.menu_open = None;
            app.update_hover();
            app.invalidate();
        });
        Command::from_id(id).and_then(|c| with_app(|app| app.command(c)).flatten())
    }
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => {
                // Validate before painting, so an invalidation requested while
                // painting is not lost.
                let _ = ValidateRect(Some(hwnd), None);
                with_app(|app| app.paint());
                LRESULT(0)
            }
            // Before the first frame the class's dark brush avoids a white
            // flash; afterwards Direct2D paints everything and erasing would
            // only cause flicker.
            WM_ERASEBKGND if with_app(|app| app.gfx.surface.is_none()) == Some(true) => DefWindowProcW(hwnd, msg, wparam, lparam),
            WM_ERASEBKGND => LRESULT(1),
            WM_SIZE => {
                let (w, h) = ((lparam.0 & 0xffff) as u32, ((lparam.0 >> 16) & 0xffff) as u32);
                with_app(|app| {
                    app.gfx.resize(w, h);
                    app.relayout();
                });
                LRESULT(0)
            }
            WM_DPICHANGED => {
                let dpi = (wparam.0 & 0xffff) as f32;
                // SAFETY: for WM_DPICHANGED, lParam points to the suggested window rectangle.
                let r = &*(lparam.0 as *const RECT);
                with_app(|app| app.gfx.set_dpi(dpi));
                let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                LRESULT(0)
            }
            WM_MOUSEWHEEL => {
                let notches = ((wparam.0 >> 16) & 0xffff) as u16 as i16 as f32 / WHEEL_DELTA as f32;
                // Wheel messages carry screen coordinates.
                let (x, y) = lparam_point(lparam);
                let mut pt = POINT { x, y };
                let _ = ScreenToClient(hwnd, &mut pt);
                let y = pt.y as f32 / dpi_scale(hwnd);
                let x = pt.x as f32 / dpi_scale(hwnd);
                let ctrl = ctrl_down();
                with_app(|app| app.on_wheel(notches, x, y, ctrl));
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let (x, y) = mouse_pos(hwnd, lparam);
                with_app(|app| app.on_mouse_move(x, y));
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                with_app(|app| app.on_mouse_leave());
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let (x, y) = mouse_pos(hwnd, lparam);
                let ctrl = ctrl_down();
                let next = with_app(|app| app.on_mouse_down(x, y, ctrl)).flatten();
                run_deferred(hwnd, next);
                LRESULT(0)
            }
            WM_LBUTTONDBLCLK => {
                let (x, y) = mouse_pos(hwnd, lparam);
                with_app(|app| app.on_double_click(x, y));
                LRESULT(0)
            }
            WM_MBUTTONUP => {
                let (x, y) = mouse_pos(hwnd, lparam);
                let next = with_app(|app| app.on_middle_click(x, y)).flatten();
                run_deferred(hwnd, next);
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                with_app(|app| app.on_mouse_up());
                LRESULT(0)
            }
            WM_SETCURSOR if (lparam.0 & 0xffff) as u32 == HTCLIENT => {
                let cursor = with_app(|app| {
                    let splitter = matches!(app.drag, Some(crate::app::Drag::Splitter(..) | crate::app::Drag::EditorSplitter(..)))
                        || matches!(app.shell_hover, Some(Hit::Splitter | Hit::EditorSplitter));
                    let hand = matches!(app.hover, Hover::Button(_))
                        || matches!(app.shell_hover, Some(Hit::Start(_) | Hit::Recent(_) | Hit::Details(_)));
                    if splitter {
                        IDC_SIZEWE
                    } else if hand {
                        IDC_HAND
                    } else {
                        IDC_ARROW
                    }
                })
                .unwrap_or(IDC_ARROW);
                let _ = SetCursor(LoadCursorW(None, cursor).ok());
                LRESULT(1)
            }
            WM_ACTIVATE => {
                if wparam.0 & 0xffff != WA_INACTIVE {
                    with_app(|app| app.on_activate());
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_KEYDOWN => {
                let (ctrl, shift) = (ctrl_down(), shift_down());
                let key = wparam.0 as u16;
                let next = with_app(|app| app.on_key(key, ctrl, shift)).flatten();
                run_deferred(hwnd, next);
                LRESULT(0)
            }
            // F10 opens the first menu, as in any Windows application.
            WM_SYSKEYDOWN if wparam.0 as u16 == VK_F10.0 => {
                run_deferred(hwnd, Some(Deferred::Menu(Menu::ALL[0])));
                LRESULT(0)
            }
            // Alt and a menu's letter opens it.
            WM_SYSCHAR => match char::from_u32(wparam.0 as u32).and_then(Menu::from_mnemonic) {
                Some(m) => {
                    run_deferred(hwnd, Some(Deferred::Menu(m)));
                    LRESULT(0)
                }
                None => DefWindowProcW(hwnd, msg, wparam, lparam),
            },
            WM_TIMER if wparam.0 == NOTICE_TIMER => {
                with_app(|app| app.clear_notice());
                LRESULT(0)
            }
            WM_DROPFILES => {
                // Each dropped file opens in its own tab.
                let drop = HDROP(wparam.0 as *mut _);
                let count = DragQueryFileW(drop, u32::MAX, None);
                let paths: Vec<String> = (0..count)
                    .filter_map(|i| {
                        let mut buffer = [0u16; 1024];
                        let len = DragQueryFileW(drop, i, Some(&mut buffer)) as usize;
                        (len > 0).then(|| String::from_utf16_lossy(&buffer[..len]))
                    })
                    .collect();
                DragFinish(drop);
                for path in paths {
                    with_app(|app| app.open(&path));
                }
                LRESULT(0)
            }
            WM_GETMINMAXINFO => {
                // SAFETY: for WM_GETMINMAXINFO, lParam points to a MINMAXINFO.
                let info = &mut *(lparam.0 as *mut MINMAXINFO);
                let dpi = GetDpiForWindow(hwnd).max(96) as i32;
                info.ptMinTrackSize.x = MIN_SIZE.0 * dpi / 96;
                info.ptMinTrackSize.y = MIN_SIZE.1 * dpi / 96;
                LRESULT(0)
            }
            // Build orders with unsaved changes are asked about first.
            WM_CLOSE => {
                while let Some(i) = with_app(|app| app.dirty_docs().first().copied()).flatten() {
                    if !confirm_close(hwnd, i) {
                        return LRESULT(0);
                    }
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            crate::ui::panels::WM_DOWNLOADED => {
                let next = with_app(|app| app.download_done()).flatten();
                run_deferred(hwnd, next);
                LRESULT(0)
            }
            WM_CHAR => {
                if let Some(c) = char::from_u32(wparam.0 as u32) {
                    with_app(|app| app.on_char(c));
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                // Release the swap chain while the window still exists: if it
                // outlives the window, process exit takes seconds and fails.
                with_app(|app| {
                    app.settings.save();
                    app.gfx.discard_surface();
                });
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
