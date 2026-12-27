//! The menus as Windows shows them: building the popup and the dark theme.

use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, HMENU, InsertMenuItemW, MENU_ITEM_STATE, MENUITEMINFOW, MFS_CHECKED, MFS_DISABLED, MFS_ENABLED, MFT_RADIOCHECK,
    MFT_SEPARATOR, MFT_STRING, MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_STRING, MIIM_SUBMENU,
};
use windows::core::{PCSTR, PWSTR, w};

use super::{Entry, Menu, State, entries};

/// Builds the native popup menu of a menu. The caller destroys it.
pub(crate) fn build(menu: Menu, st: &State) -> HMENU {
    fill(&entries(menu, st))
}

pub(super) fn fill(entries: &[Entry]) -> HMENU {
    // SAFETY: the menu is ours; each item's text buffer lives until `InsertMenuItemW` has copied it.
    unsafe {
        let Ok(h) = CreatePopupMenu() else { return HMENU::default() };
        for (pos, e) in entries.iter().enumerate() {
            let mut mii = MENUITEMINFOW { cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32, ..Default::default() };
            let mut text: Vec<u16>;
            match e {
                Entry::Separator => {
                    mii.fMask = MIIM_FTYPE;
                    mii.fType = MFT_SEPARATOR;
                    text = Vec::new();
                }
                Entry::Item { command, checked, radio, enabled } => {
                    let label = match command.shortcut() {
                        "" => command.text(),
                        k => format!("{}\t{k}", command.text()),
                    };
                    text = label.encode_utf16().chain([0]).collect();
                    mii.fMask = MIIM_ID | MIIM_STRING | MIIM_FTYPE | MIIM_STATE;
                    mii.fType = if *radio { MFT_RADIOCHECK } else { MFT_STRING };
                    mii.fState =
                        MENU_ITEM_STATE(if *checked { MFS_CHECKED.0 } else { 0 } | if *enabled { MFS_ENABLED.0 } else { MFS_DISABLED.0 });
                    mii.wID = command.id();
                }
                Entry::Path { command, text: label } => {
                    text = label.encode_utf16().chain([0]).collect();
                    mii.fMask = MIIM_ID | MIIM_STRING | MIIM_FTYPE;
                    mii.fType = MFT_STRING;
                    mii.wID = command.id();
                }
                Entry::Sub { text: label, entries } => {
                    text = label.encode_utf16().chain([0]).collect();
                    mii.fMask = MIIM_STRING | MIIM_SUBMENU;
                    mii.hSubMenu = fill(entries);
                }
                Entry::Note(label) => {
                    text = label.encode_utf16().chain([0]).collect();
                    mii.fMask = MIIM_STRING | MIIM_STATE;
                    mii.fState = MFS_DISABLED;
                }
            }
            if !text.is_empty() {
                mii.dwTypeData = PWSTR(text.as_mut_ptr());
            }
            let _ = InsertMenuItemW(h, pos as u32, true, &raw const mii);
        }
        h
    }
}

/// Asks Windows to draw popup menus dark, to match the window.
///
/// It uses `SetPreferredAppMode` from `uxtheme.dll`, which Windows exports only
/// by ordinal (135) since Windows 10 1903. If it is missing the menus are
/// simply light.
pub(crate) fn enable_dark() {
    // SAFETY: see the comment on the ordinals below; the library stays loaded for the life of the process.
    unsafe {
        let Ok(uxtheme) = LoadLibraryW(w!("uxtheme.dll")) else { return };
        // SAFETY: ordinal 135 is `PreferredAppMode SetPreferredAppMode(PreferredAppMode)`
        // and 136 is `void FlushMenuThemes()`.
        if let Some(set_mode) = GetProcAddress(uxtheme, PCSTR(135usize as *const u8)) {
            let set_mode: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(set_mode);
            set_mode(2); // ForceDark
        }
        if let Some(flush) = GetProcAddress(uxtheme, PCSTR(136usize as *const u8)) {
            let flush: unsafe extern "system" fn() = std::mem::transmute(flush);
            flush();
        }
    }
}
