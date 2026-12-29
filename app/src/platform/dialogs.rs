//! Message boxes and the system's file dialogs.
//!
//! All of them run their own message loop, during which the main window keeps
//! receiving `WM_PAINT`: they must be called without `App` borrowed.

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FILEOPENDIALOGOPTIONS, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog,
    FileSaveDialog, IFileDialog, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    IDCANCEL, IDOK, IDYES, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OKCANCEL, MB_YESNO, MB_YESNOCANCEL, MESSAGEBOX_RESULT,
    MESSAGEBOX_STYLE, MessageBoxW,
};
use windows::core::{HSTRING, PCWSTR};

use crate::strings as s;

/// Shows a message box and returns the button chosen.
fn message_box(hwnd: Option<HWND>, title: &str, text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    // SAFETY: both strings live until the call returns; the window, if any, is ours.
    unsafe { MessageBoxW(hwnd, &HSTRING::from(text), &HSTRING::from(title), style) }
}

/// Shows an error.
pub(crate) fn show_error(text: &str) {
    message_box(None, s::APP_NAME, text, MB_ICONERROR);
}

/// Shows a message.
pub(crate) fn inform(hwnd: HWND, title: &str, text: &str) {
    message_box(Some(hwnd), title, text, MB_ICONINFORMATION);
}

/// Explains what comes next; whether the user goes on.
pub(crate) fn go_on(hwnd: HWND, title: &str, text: &str) -> bool {
    message_box(Some(hwnd), title, text, MB_OKCANCEL | MB_ICONINFORMATION) == IDOK
}

/// Asks before doing something; whether the user accepts.
pub(crate) fn confirm(hwnd: HWND, title: &str, text: &str) -> bool {
    message_box(Some(hwnd), title, text, MB_OKCANCEL | MB_ICONQUESTION) == IDOK
}

/// Asks a yes or no question.
pub(crate) fn ask(hwnd: HWND, title: &str, text: &str) -> bool {
    message_box(Some(hwnd), title, text, MB_YESNO | MB_ICONQUESTION) == IDYES
}

/// Shows a message that ends in a yes or no offer.
pub(crate) fn offer(hwnd: HWND, title: &str, text: &str) -> bool {
    message_box(Some(hwnd), title, text, MB_YESNO | MB_ICONINFORMATION) == IDYES
}

/// Asks a yes or no question that is one of many; `None` stops asking.
pub(crate) fn ask_or_stop(hwnd: HWND, title: &str, text: &str) -> Option<bool> {
    match message_box(Some(hwnd), title, text, MB_YESNOCANCEL | MB_ICONQUESTION) {
        IDCANCEL => None,
        answer => Some(answer == IDYES),
    }
}

/// A kind of file offered by a dialog: its name, and the pattern of its files
/// (several are separated by `;`).
#[derive(Clone, Copy)]
pub(crate) struct FileType<'a> {
    pub name: &'a str,
    pub pattern: &'a str,
}

/// What an Open dialog says and offers.
pub(crate) struct Open<'a> {
    pub title: &'a str,
    /// Text of the button that accepts.
    pub button: &'a str,
    pub types: &'a [FileType<'a>],
    /// Folder it starts in the first time; afterwards Windows remembers the last one.
    pub start: &'a Path,
}

/// What a Save dialog says and offers.
pub(crate) struct Save<'a> {
    pub title: &'a str,
    pub types: &'a [FileType<'a>],
    /// Extension added to a name written without one.
    pub extension: &'a str,
    /// Folder it starts in; created if missing, since the dialog needs it to show it.
    pub folder: &'a Path,
    /// File name suggested.
    pub name: &'a str,
}

/// Asks for a folder, starting at `start`.
pub(crate) fn pick_folder(hwnd: HWND, start: &Path) -> Option<PathBuf> {
    let t = s::tr();
    let dialog = open_dialog()?;
    prepare(&dialog, FOS_PATHMUSTEXIST | FOS_PICKFOLDERS, t.folder_title, t.folder_button)?;
    if let Some(item) = shell_item(existing(start)) {
        // SAFETY: the dialog and the folder are live COM objects of this thread.
        let _ = unsafe { dialog.SetFolder(&item) };
    }
    show(&dialog, hwnd)
}

/// Asks for a replay, a build order or a map to open in the viewer.
pub(crate) fn open_document(hwnd: HWND, start: &Path) -> Option<PathBuf> {
    let t = s::tr();
    let types = [
        FileType { name: t.open_filter_known, pattern: "*.rep;*.bo;*.scx;*.scm" },
        FileType { name: t.open_filter_replays, pattern: "*.rep" },
        FileType { name: t.open_filter_bo, pattern: "*.bo" },
        FileType { name: t.open_filter_maps, pattern: "*.scx;*.scm" },
        FileType { name: t.open_filter_all, pattern: "*.*" },
    ];
    open(hwnd, &Open { title: t.open_title, button: t.open_button, types: &types, start: existing(start) })
}

/// Shows the system's Open dialog; returns the file chosen.
pub(crate) fn open(hwnd: HWND, request: &Open) -> Option<PathBuf> {
    let dialog = open_dialog()?;
    prepare(&dialog, FOS_PATHMUSTEXIST | FOS_FILEMUSTEXIST, request.title, request.button)?;
    offer_types(&dialog, request.types);
    let _ = std::fs::create_dir_all(request.start);
    if let Some(item) = shell_item(request.start) {
        // SAFETY: the dialog and the folder are live COM objects of this thread.
        let _ = unsafe { dialog.SetDefaultFolder(&item) };
    }
    show(&dialog, hwnd)
}

/// Shows the system's Save dialog; returns the path chosen.
pub(crate) fn save(hwnd: HWND, request: &Save) -> Option<PathBuf> {
    // SAFETY: creates a COM object of the class asked for; COM is initialised on this thread.
    let dialog: IFileDialog = unsafe { CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER) }.ok()?;
    prepare(&dialog, FOS_PATHMUSTEXIST | FOS_OVERWRITEPROMPT, request.title, s::tr().save_button)?;
    offer_types(&dialog, request.types);
    // SAFETY: the dialog is a live COM object and copies both strings.
    unsafe {
        let _ = dialog.SetDefaultExtension(&HSTRING::from(request.extension));
        let _ = dialog.SetFileName(&HSTRING::from(request.name));
    }
    let _ = std::fs::create_dir_all(request.folder);
    if let Some(item) = shell_item(request.folder) {
        // SAFETY: the dialog and the folder are live COM objects of this thread.
        let _ = unsafe { dialog.SetFolder(&item) };
    }
    show(&dialog, hwnd)
}

/// Asks where to save a build order, starting in `folder` with the file name `name`.
pub(crate) fn save_build_order(hwnd: HWND, folder: &Path, name: &str) -> Option<PathBuf> {
    let t = s::tr();
    let types = [FileType { name: t.open_filter_bo, pattern: "*.bo" }];
    save(hwnd, &Save { title: t.save_title, types: &types, extension: buildorder::bo::EXTENSION, folder, name })
}

/// Asks where to save the file of a map, starting in `folder` with the file name `name`.
pub(crate) fn save_map(hwnd: HWND, folder: &Path, name: &str) -> Option<PathBuf> {
    let t = s::tr();
    let types = [FileType { name: t.open_filter_maps, pattern: "*.scx;*.scm" }];
    save(hwnd, &Save { title: t.maps_save_title, types: &types, extension: "scx", folder, name })
}

/// Asks where to save a replay, starting in `folder` with the file name `name`.
pub(crate) fn save_replay(hwnd: HWND, folder: &Path, name: &str) -> Option<PathBuf> {
    let t = s::tr();
    let types = [FileType { name: t.open_filter_replays, pattern: "*.rep" }];
    save(hwnd, &Save { title: t.players_save_title, types: &types, extension: "rep", folder, name })
}

fn open_dialog() -> Option<IFileDialog> {
    // SAFETY: creates a COM object of the class asked for; COM is initialised on this thread.
    unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) }.ok()
}

/// Sets what every dialog has: its options, title and button.
fn prepare(dialog: &IFileDialog, options: FILEOPENDIALOGOPTIONS, title: &str, button: &str) -> Option<()> {
    // SAFETY: the dialog is a live COM object and copies both strings.
    unsafe {
        let options = dialog.GetOptions().ok()? | FOS_FORCEFILESYSTEM | options;
        dialog.SetOptions(options).ok()?;
        let _ = dialog.SetTitle(&HSTRING::from(title));
        let _ = dialog.SetOkButtonLabel(&HSTRING::from(button));
    }
    Some(())
}

/// Sets the file types a dialog offers; the first one is chosen at first.
fn offer_types(dialog: &IFileDialog, types: &[FileType]) {
    let names: Vec<HSTRING> = types.iter().map(|t| HSTRING::from(t.name)).collect();
    let patterns: Vec<HSTRING> = types.iter().map(|t| HSTRING::from(t.pattern)).collect();
    let specs: Vec<COMDLG_FILTERSPEC> =
        names.iter().zip(&patterns).map(|(n, p)| COMDLG_FILTERSPEC { pszName: PCWSTR(n.as_ptr()), pszSpec: PCWSTR(p.as_ptr()) }).collect();
    // SAFETY: `names` and `patterns`, which the specs point into, outlive the
    // call, and the dialog copies them.
    let _ = unsafe { dialog.SetFileTypes(&specs) };
}

/// The folder if it exists, else the nearest one above it that does.
fn existing(folder: &Path) -> &Path {
    folder.ancestors().find(|f| f.is_dir()).unwrap_or(folder)
}

/// A folder as the shell names it, if it exists.
fn shell_item(folder: &Path) -> Option<IShellItem> {
    // SAFETY: the path is a null-terminated string that outlives the call.
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(folder.as_os_str()), None) }.ok()
}

/// Runs a dialog; the path chosen, or `None` if the user cancelled.
fn show(dialog: &IFileDialog, hwnd: HWND) -> Option<PathBuf> {
    // SAFETY: the dialog is a live COM object and `hwnd` is our window. The
    // name returned is ours to free, once, after copying it.
    unsafe {
        dialog.Show(Some(hwnd)).ok()?;
        let name = dialog.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = name.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(name.0 as *const _));
        path
    }
}
