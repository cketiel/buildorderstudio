//! The main window: class registration, creation and the window procedure.
//!
//! | Module | Purpose |
//! | --- | --- |
//! | `deferred` | What the application asks for once its state is released |
//! | `proposals` | Proposals to the official database |
//! | `reviews` | The maintainer's tools over replays and database copies |

mod deferred;
mod proposals;
mod reviews;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, ScreenToClient, ValidateRect};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_F10, VK_SHIFT};
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, GetSystemMetrics,
    HICON, HTCLIENT, IDC_ARROW, IDC_HAND, IDC_SIZEWE, IMAGE_ICON, LR_DEFAULTCOLOR, LoadCursorW, LoadIconW, LoadImageW, MINMAXINFO, MSG,
    PostQuitMessage, RegisterClassExW, SIZE_MINIMIZED, SM_CXSMICON, SM_CYSMICON, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SetCursor,
    SetWindowPos, TranslateMessage, WHEEL_DELTA, WM_ACTIVATE, WM_CHAR, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_DROPFILES, WM_ERASEBKGND,
    WM_GETMINMAXINFO, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT,
    WM_RBUTTONDOWN, WM_SETCURSOR, WM_SIZE, WM_SYSCHAR, WM_SYSKEYDOWN, WM_TIMER, WNDCLASSEXW, WS_EX_ACCEPTFILES, WS_OVERLAPPEDWINDOW,
};
use windows::core::{HSTRING, PCWSTR, Result, w};

use crate::app::players_space::PLAYERS_TIMER;
use crate::app::{App, Deferred, Drag, NOTICE_TIMER, with_app};
use crate::strings as s;
use crate::ui::menu::Menu;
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
pub(crate) fn create() -> Result<HWND> {
    // SAFETY: the class structure, its strings and the attribute values
    // outlive the calls that read them; `wndproc` has the signature Windows
    // expects; the resource id is passed as a pointer, as `MAKEINTRESOURCE` does.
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
        RegisterClassExW(&raw const wc);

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
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast(), 4);
        let caption = theme::colorref(theme::PANEL);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_CAPTION_COLOR, (&raw const caption).cast(), 4);
        DragAcceptFiles(hwnd, true);
        Ok(hwnd)
    }
}

/// Runs the message loop until the window closes; returns the exit code.
pub(crate) fn run_message_loop() -> i32 {
    let mut msg = MSG::default();
    // SAFETY: the message loop of this thread's windows; `msg` is ours.
    unsafe {
        while GetMessageW(&raw mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&raw const msg);
            DispatchMessageW(&raw const msg);
        }
    }
    msg.wParam.0 as i32
}

/// DPI of the monitor a window is on.
pub(crate) fn dpi(hwnd: HWND) -> u32 {
    // SAFETY: `hwnd` is our window; for any other the answer would be 0.
    unsafe { GetDpiForWindow(hwnd) }.max(96)
}

/// Physical pixels per logical pixel for a window.
pub(crate) fn dpi_scale(hwnd: HWND) -> f32 {
    dpi(hwnd) as f32 / 96.0
}

/// Signed low and high words of an `LPARAM` (pointer coordinates).
fn lparam_point(lparam: LPARAM) -> (i32, i32) {
    let x = i32::from((lparam.0 & 0xffff) as u16 as i16);
    let y = i32::from(((lparam.0 >> 16) & 0xffff) as u16 as i16);
    (x, y)
}

/// Client coordinates of a mouse message, in logical pixels.
fn mouse_pos(hwnd: HWND, lparam: LPARAM) -> (f32, f32) {
    let (x, y) = lparam_point(lparam);
    let s = dpi_scale(hwnd);
    (x as f32 / s, y as f32 / s)
}

fn ctrl_down() -> bool {
    key_down(VK_CONTROL)
}

fn shift_down() -> bool {
    key_down(VK_SHIFT)
}

fn key_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: reads the state of a key; it has no requirements.
    unsafe { GetKeyState(i32::from(key.0)) < 0 }
}

/// The default handling of a message.
fn default(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: called from `wndproc` with the message it was given.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// The files of a drop, as paths.
fn dropped_files(drop: HDROP) -> Vec<String> {
    // SAFETY: `drop` comes from `WM_DROPFILES` and is ours until
    // `DragFinish`, called once after the last use.
    unsafe {
        let count = DragQueryFileW(drop, u32::MAX, None);
        let paths = (0..count)
            .filter_map(|i| {
                let mut buffer = [0u16; 1024];
                let len = DragQueryFileW(drop, i, Some(&mut buffer)) as usize;
                (len > 0).then(|| String::from_utf16_lossy(&buffer[..len]))
            })
            .collect();
        DragFinish(drop);
        paths
    }
}

/// Handles the messages of the main window.
extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            // Validate before painting, so an invalidation requested while
            // painting is not lost.
            // SAFETY: `hwnd` is our window.
            let _ = unsafe { ValidateRect(Some(hwnd), None) };
            with_app(App::paint);
            LRESULT(0)
        }
        // Before the first frame the class's dark brush avoids a white
        // flash; afterwards Direct2D paints everything and erasing would
        // only cause flicker.
        WM_ERASEBKGND if with_app(|app| app.gfx.surface.is_none()) == Some(true) => default(hwnd, msg, wparam, lparam),
        WM_ERASEBKGND => LRESULT(1),
        // A minimised window has no size: everything waits as it was until it is back.
        WM_SIZE if wparam.0 as u32 == SIZE_MINIMIZED => LRESULT(0),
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
            // SAFETY: for WM_DPICHANGED, lParam points to the suggested window
            // rectangle; it is copied.
            let r = unsafe { *(lparam.0 as *const RECT) };
            with_app(|app| app.gfx.set_dpi(dpi));
            let flags = SWP_NOZORDER | SWP_NOACTIVATE;
            // SAFETY: `hwnd` is our window.
            let _ = unsafe { SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, flags) };
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let notches = f32::from(((wparam.0 >> 16) & 0xffff) as u16 as i16) / WHEEL_DELTA as f32;
            // Wheel messages carry screen coordinates.
            let (x, y) = lparam_point(lparam);
            let mut pt = POINT { x, y };
            // SAFETY: `hwnd` is our window and `pt` a point of ours.
            let _ = unsafe { ScreenToClient(hwnd, &raw mut pt) };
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
            with_app(App::on_mouse_leave);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = mouse_pos(hwnd, lparam);
            let ctrl = ctrl_down();
            let next = with_app(|app| app.on_mouse_down(x, y, ctrl)).flatten();
            deferred::run(hwnd, next);
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            let (x, y) = mouse_pos(hwnd, lparam);
            with_app(|app| app.on_double_click(x, y));
            LRESULT(0)
        }
        WM_RBUTTONDOWN => {
            let (x, y) = mouse_pos(hwnd, lparam);
            with_app(|app| app.on_right_click(x, y));
            LRESULT(0)
        }
        WM_MBUTTONUP => {
            let (x, y) = mouse_pos(hwnd, lparam);
            let next = with_app(|app| app.on_middle_click(x, y)).flatten();
            deferred::run(hwnd, next);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            with_app(App::on_mouse_up);
            LRESULT(0)
        }
        WM_SETCURSOR if (lparam.0 & 0xffff) as u32 == HTCLIENT => {
            let cursor = with_app(|app| {
                let splitter = matches!(app.drag, Some(Drag::Splitter(..) | Drag::EditorSplitter(..)))
                    || matches!(app.shell_hover, Some(Hit::Splitter | Hit::EditorSplitter));
                let hand = matches!(app.hover, Hover::Button(_))
                    || app.map_hover.is_some_and(crate::ui::map_view::Hit::is_button)
                    || app.maps_hover.is_some_and(crate::ui::maps::Hit::is_button)
                    || app.players_hover.is_some_and(crate::ui::players::Hit::is_button)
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
            // SAFETY: `cursor` is one of the system's.
            unsafe { SetCursor(LoadCursorW(None, cursor).ok()) };
            LRESULT(1)
        }
        WM_ACTIVATE => {
            if wparam.0 & 0xffff != WA_INACTIVE {
                with_app(App::on_activate);
            }
            default(hwnd, msg, wparam, lparam)
        }
        WM_KEYDOWN => {
            let (ctrl, shift) = (ctrl_down(), shift_down());
            let key = wparam.0 as u16;
            let next = with_app(|app| app.on_key(key, ctrl, shift)).flatten();
            deferred::run(hwnd, next);
            LRESULT(0)
        }
        // F10 opens the first menu, as in any Windows application.
        WM_SYSKEYDOWN if wparam.0 as u16 == VK_F10.0 => {
            deferred::run(hwnd, Some(Deferred::Menu(Menu::ALL[0])));
            LRESULT(0)
        }
        // Alt and a menu's letter opens it.
        WM_SYSCHAR => match char::from_u32(wparam.0 as u32).and_then(Menu::from_mnemonic) {
            Some(m) => {
                deferred::run(hwnd, Some(Deferred::Menu(m)));
                LRESULT(0)
            }
            None => default(hwnd, msg, wparam, lparam),
        },
        WM_TIMER if wparam.0 == NOTICE_TIMER => {
            with_app(App::clear_notice);
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == PLAYERS_TIMER => {
            with_app(App::ask_for_games);
            LRESULT(0)
        }
        WM_DROPFILES => {
            // Each dropped file opens in its own tab.
            let paths = dropped_files(HDROP(wparam.0 as *mut _));
            for path in paths {
                with_app(|app| app.open(&path));
            }
            LRESULT(0)
        }
        WM_GETMINMAXINFO => {
            // SAFETY: for WM_GETMINMAXINFO, lParam points to a MINMAXINFO that
            // is ours to change until the message is answered.
            let info = unsafe { &mut *(lparam.0 as *mut MINMAXINFO) };
            let dpi = dpi(hwnd) as i32;
            info.ptMinTrackSize.x = MIN_SIZE.0 * dpi / 96;
            info.ptMinTrackSize.y = MIN_SIZE.1 * dpi / 96;
            LRESULT(0)
        }
        // Build orders with unsaved changes are asked about first.
        WM_CLOSE => {
            while let Some(i) = with_app(|app| app.dirty_docs().first().copied()).flatten() {
                if !deferred::confirm_close(hwnd, i) {
                    return LRESULT(0);
                }
            }
            default(hwnd, msg, wparam, lparam)
        }
        crate::services::game_art::WM_ART => {
            with_app(|app| {
                app.art.receive();
                app.invalidate();
            });
            LRESULT(0)
        }
        crate::ui::panels::WM_DOWNLOADED => {
            let next = with_app(App::download_done).flatten();
            deferred::run(hwnd, next);
            LRESULT(0)
        }
        crate::app::maps_space::WM_MAP_DOWNLOADED => {
            let next = with_app(App::map_downloaded).flatten();
            deferred::run(hwnd, next);
            LRESULT(0)
        }
        crate::services::players::WM_PLAYERS => {
            let next = with_app(App::players_news).flatten();
            deferred::run(hwnd, next);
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
            // SAFETY: ends the message loop of this thread.
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => default(hwnd, msg, wparam, lparam),
    }
}
