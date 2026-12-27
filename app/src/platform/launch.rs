//! Opening things outside the window: the browser, Windows Explorer, a text
//! editor or another instance of the application.
//!
//! `ShellExecute` does it all. `std::process::Command` would add tens of
//! kilobytes to the executable for a single call.

use std::ffi::OsStr;
use std::path::Path;

use windows::Win32::UI::Shell::{ASSOCF_NONE, ASSOCSTR_EXECUTABLE, AssocQueryStringW, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PWSTR, w};

/// Opens a file, folder, address or program the way Explorer would.
fn shell_open(target: impl AsRef<OsStr>, arguments: Option<&str>) {
    let target = HSTRING::from(target.as_ref());
    let arguments = HSTRING::from(arguments.unwrap_or_default());
    // SAFETY: every string is null-terminated and outlives the call.
    unsafe {
        ShellExecuteW(None, w!("open"), &target, &arguments, None, SW_SHOWNORMAL);
    }
}

/// Opens a web address in the default browser.
pub(crate) fn open_url(url: &str) {
    shell_open(url, None);
}

/// Shows a folder in Windows Explorer.
pub(crate) fn open_in_explorer(dir: &Path) {
    shell_open(dir, None);
}

/// Opens a text file in the program Windows has for its extension, or in
/// Notepad when there is none (instead of the "Open with" dialog).
pub(crate) fn open_in_editor(path: &Path) {
    if has_program(path) {
        shell_open(path, None);
    } else {
        shell_open("notepad.exe", Some(&quoted(path)));
    }
}

/// Opens a file in another instance of the application.
pub(crate) fn open_in_new_window(path: &Path) {
    if let Ok(exe) = std::env::current_exe() {
        shell_open(exe, Some(&quoted(path)));
    }
}

/// Tells whether Windows has a program for files with this extension.
fn has_program(path: &Path) -> bool {
    let extension = HSTRING::from(format!(".{}", path.extension().unwrap_or_default().to_string_lossy()));
    let mut program = [0u16; 512];
    let mut len = program.len() as u32;
    // SAFETY: `len` is the size of the buffer, which outlives the call.
    unsafe { AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_EXECUTABLE, &extension, None, Some(PWSTR(program.as_mut_ptr())), &raw mut len) }
        .is_ok()
}

/// A path as one command line argument.
fn quoted(path: &Path) -> String {
    format!("\"{}\"", path.display())
}
