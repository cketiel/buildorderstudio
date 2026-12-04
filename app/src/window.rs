//! Win32 window: class registration, creation and the window procedure.

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, ScreenToClient, ValidateRect};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::Dialogs::{GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL};
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, PWSTR, Result, w};

use crate::app::with_app;
use crate::strings as s;
use crate::theme;
use crate::view::Hover;

/// Sent when the pointer leaves the window (requested with `TrackMouseEvent`).
/// Not exported by the `windows` crate features this project enables.
const WM_MOUSELEAVE: u32 = 0x02a3;
/// Initial client size, in logical pixels.
const INITIAL_SIZE: (i32, i32) = (1100, 860);
/// Minimum window size, in logical pixels.
const MIN_SIZE: (i32, i32) = (760, 420);
/// Resource ID of the application icon (see `build.rs`).
const ICON_ID: u16 = 1;

/// Registers the window class and creates the main window, hidden.
pub fn create() -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = w!("BuildBaseWindow");
        let icon = PCWSTR(ICON_ID as usize as *const u16);
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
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

/// Shows the Open dialog and returns the chosen path.
///
/// It must be called without `App` borrowed: the dialog runs its own message
/// loop, and the main window keeps receiving `WM_PAINT` while it is open.
fn pick_replay(hwnd: HWND) -> Option<String> {
    let filter: Vec<u16> = s::tr().open_filter.encode_utf16().collect();
    let mut buffer = [0u16; 1024];
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(buffer.as_mut_ptr()),
        nMaxFile: buffer.len() as u32,
        Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST,
        ..Default::default()
    };
    if !unsafe { GetOpenFileNameW(&mut ofn) }.as_bool() {
        return None;
    }
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..len]))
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
                let ctrl = ctrl_down();
                with_app(|app| app.on_wheel(notches, y, ctrl));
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
                with_app(|app| app.on_mouse_down(x, y, ctrl));
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                with_app(|app| app.on_mouse_up());
                LRESULT(0)
            }
            WM_SETCURSOR if (lparam.0 & 0xffff) as u32 == HTCLIENT => {
                let hand = with_app(|app| matches!(app.hover, Hover::Button(_))).unwrap_or(false);
                let _ = SetCursor(LoadCursorW(None, if hand { IDC_HAND } else { IDC_ARROW }).ok());
                LRESULT(1)
            }
            WM_KEYDOWN => {
                let ctrl = ctrl_down();
                let key = wparam.0 as u16;
                if ctrl && key == b'O' as u16 {
                    if let Some(path) = pick_replay(hwnd) {
                        with_app(|app| app.open(&path));
                    }
                    return LRESULT(0);
                }
                with_app(|app| app.on_key(key, ctrl));
                LRESULT(0)
            }
            WM_DROPFILES => {
                let drop = HDROP(wparam.0 as *mut _);
                let mut buffer = [0u16; 1024];
                let len = DragQueryFileW(drop, 0, Some(&mut buffer)) as usize;
                DragFinish(drop);
                if len > 0 {
                    let path = String::from_utf16_lossy(&buffer[..len]);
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
            WM_DESTROY => {
                // Release the swap chain while the window still exists: if it
                // outlives the window, process exit takes seconds and fails.
                with_app(|app| app.gfx.discard_surface());
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
