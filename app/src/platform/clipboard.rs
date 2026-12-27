//! The clipboard, as text.

use windows::Win32::Foundation::{HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::core::PCWSTR;

/// The clipboard, open for this thread; closed when dropped.
struct Clipboard;

impl Clipboard {
    fn open() -> Option<Clipboard> {
        // SAFETY: opening the clipboard without an owner window has no requirements.
        unsafe { OpenClipboard(None) }.ok().map(|()| Clipboard)
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        // SAFETY: the clipboard is open: only `Clipboard::open` makes this value.
        let _ = unsafe { CloseClipboard() };
    }
}

/// Text on the clipboard, if any.
pub(crate) fn text() -> Option<String> {
    let _open = Clipboard::open()?;
    // SAFETY: the clipboard is open and stays so until the end of the
    // function, so the block it lends is valid. `CF_UNICODETEXT` data is a
    // null-terminated UTF-16 string, read only while the block is locked.
    unsafe {
        let block = HGLOBAL(GetClipboardData(u32::from(CF_UNICODETEXT.0)).ok()?.0);
        let wide = PCWSTR(GlobalLock(block) as *const u16);
        if wide.is_null() {
            return None;
        }
        let text = String::from_utf16_lossy(wide.as_wide());
        let _ = GlobalUnlock(block);
        Some(text)
    }
}

/// Puts text on the clipboard. Nothing happens if another program holds it.
pub(crate) fn set_text(text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let Some(_open) = Clipboard::open() else { return };
    // SAFETY: the clipboard is open. The block holds `wide.len()` UTF-16 units
    // and is written only while locked; once handed over, the clipboard owns it
    // and it is not touched again.
    unsafe {
        let _ = EmptyClipboard();
        let Ok(block) = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2) else { return };
        let to = GlobalLock(block).cast::<u16>();
        if !to.is_null() {
            std::ptr::copy_nonoverlapping(wide.as_ptr(), to, wide.len());
            let _ = GlobalUnlock(block);
            let _ = SetClipboardData(u32::from(CF_UNICODETEXT.0), Some(HANDLE(block.0)));
        }
    }
}
