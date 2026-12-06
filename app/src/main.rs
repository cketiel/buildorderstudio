//! Build Order Studio: a StarCraft: Brood War replay build order viewer for Windows.
//!
//! A single Win32 window drawn with Direct2D. Everything runs in one process,
//! and all drawing happens on the window thread.
//!
//! Modules:
//!
//! - [`app`]: application state and input handling;
//! - [`window`]: window creation, the window procedure and the file dialogs;
//! - [`shell`]: the window around the viewer (menu bar, side bar, tabs,
//!   start page, status bar);
//! - [`explorer`]: the folder tree of the side bar;
//! - [`settings`]: what is kept between sessions, and the folders used;
//! - [`bo`]: `.bo` build order files;
//! - [`editor`] and [`editing`]: the build order editor panel and the changes it makes;
//! - [`layout`]: card positions, computed once per change;
//! - [`menu`]: commands and the menus that hold them;
//! - [`view`]: painting of the build order viewer;
//! - [`gfx`]: Direct2D and DirectWrite resources;
//! - [`icons`] and [`icon_map`]: the embedded icon atlas;
//! - [`i18n`], [`strings`] and [`theme`]: interface languages, user-facing
//!   text and colours;
//! - [`bench`]: the rendering benchmark mode.

#![windows_subsystem = "windows"]

mod app;
mod bench;
mod cli;
mod document;
mod i18n;
mod platform;
mod services;
mod settings;
mod strings;
mod ui;

use std::time::Instant;

use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::{DestroyWindow, SW_SHOW, ShowWindow};
use windows::core::Result;

use app::{App, with_app};
use platform::{gfx, window};
use ui::menu;

fn run() -> Result<()> {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    // Command-line tools run without a window.
    if let Some(code) = cli::run(&raw) {
        std::process::exit(code);
    }
    let started = Instant::now();
    let settings = settings::Settings::load();
    // The language comes first: every later message depends on it.
    let args = i18n::select(std::env::args().skip(1).collect(), settings.lang);
    // The Direct3D device and the icon atlas are prepared on another thread
    // while the window and DirectWrite start up.
    let device = gfx::PendingDevice::spawn();
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // The file dialogs are COM objects.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
    }
    menu::enable_dark();
    let hwnd = window::create()?;
    let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
    let gfx = gfx::Gfx::new(dpi as f32, device)?;
    app::install(App::new(hwnd, gfx, started, settings));

    if args.first().map(String::as_str) == Some("--bench") && args.len() >= 3 {
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        bench::run(&args[1], &args[2..]);
        // As on a normal close, the window (and its surface) is destroyed before exiting.
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
        std::process::exit(0);
    }

    // Replays passed on the command line ("Open with", dropped on the .exe,
    // or "Open in a new window"), each in its own tab.
    with_app(|app| {
        app.relayout();
        for path in &args {
            app.open(path);
        }
    });

    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
    }
    let code = window::run_message_loop();
    // Exit directly: there is no need to release the Direct2D resources one by one.
    std::process::exit(code);
}

fn main() {
    if let Err(e) = run() {
        window::show_error(&strings::startup_error(&e));
    }
}
