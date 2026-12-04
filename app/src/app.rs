//! Application state and its reactions to user input.
//!
//! [`App`] lives in a thread-local slot on the window thread and is reached
//! through [`with_app`]. Window messages are translated into calls on it by
//! the `window` module.

use std::cell::RefCell;
use std::time::{Duration, Instant};

use rep_core::build_order::BuildOrder;
use windows::Win32::Foundation::{D2DERR_RECREATE_TARGET, HWND, RECT};
use windows::Win32::Graphics::Dxgi::{DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET};
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, SetWindowTextW};
use windows::core::HSTRING;

use crate::gfx::{self, Gfx};
use crate::layout::{self, Layout, Options, ViewMode};
use crate::strings as s;
use crate::theme;
use crate::view::{self, Action, Button, Filter, Hover};

pub const ZOOM_MIN: f32 = 0.25;
pub const ZOOM_MAX: f32 = 8.0;
/// Zoom factor of one wheel notch or key press.
pub const ZOOM_STEP: f32 = 1.25;
/// Scroll distance of one arrow key press, in logical pixels.
const ARROW_STEP: f32 = 80.0;
/// Speed of the scroll animation (exponential smoothing rate, per second).
const SCROLL_SMOOTHING: f32 = 18.0;
/// The first frames load fonts and glyphs, so their timing is not shown.
const WARMUP_FRAMES: u32 = 3;

/// An open replay.
pub struct Doc {
    pub bo: BuildOrder,
    pub file_name: String,
}

pub struct App {
    pub hwnd: HWND,
    pub gfx: Gfx,
    pub doc: Option<Doc>,
    /// Last error opening a file, shown in the empty state.
    pub error: Option<String>,
    pub options: Options,
    pub layout: Layout,
    pub buttons: Vec<Button>,
    /// Displayed scroll offset, in logical pixels.
    pub scroll: f32,
    /// Target of the scroll animation.
    pub scroll_target: f32,
    /// Time of the last animation step.
    pub last_tick: Instant,
    pub hover: Hover,
    /// Pointer position, in logical window coordinates.
    pub mouse: (f32, f32),
    /// `TrackMouseEvent` is active, so `WM_MOUSELEAVE` will arrive.
    pub tracking_mouse: bool,
    /// Thumb drag in progress: (initial pointer y, initial scroll offset).
    pub drag: Option<(f32, f32)>,
    /// Process start, for the start-up time.
    pub started: Instant,
    pub startup_ms: Option<f64>,
    pub parse_ms: Option<f64>,
    /// Duration of the last frame (from `BeginDraw` to `EndDraw`).
    pub frame_ms: f64,
    /// Breakdown of the last frame: draw calls, `EndDraw` and `Present`, in ms.
    pub prof: [f64; 3],
    /// Frames drawn since the replay was opened.
    pub frames: u32,
    /// Card texts still to lay out (done after a frame has been presented).
    pub prewarm_pending: bool,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Installs the application state for the current thread.
pub fn install(app: App) {
    APP.with(|cell| *cell.borrow_mut() = Some(app));
}

/// Runs `f` on the application state.
///
/// Returns `None` if the state does not exist yet or is already borrowed (a
/// re-entrant message, such as one Windows sends from inside another handler).
pub fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(f))
}

impl App {
    /// Creates the state for a window that has no replay open yet.
    pub fn new(hwnd: HWND, gfx: Gfx, started: Instant) -> Self {
        Self {
            hwnd,
            gfx,
            doc: None,
            error: None,
            options: Options::default(),
            layout: Layout::empty(),
            buttons: Vec::new(),
            scroll: 0.0,
            scroll_target: 0.0,
            last_tick: Instant::now(),
            hover: Hover::None,
            mouse: (-1.0, -1.0),
            tracking_mouse: false,
            drag: None,
            started,
            startup_ms: None,
            parse_ms: None,
            frame_ms: 0.0,
            prof: [0.0; 3],
            frames: 0,
            prewarm_pending: false,
        }
    }

    /// Opens a replay from disk, or records the error.
    pub fn open(&mut self, path: &str) {
        // Only parsing is timed; the disk read depends on the system cache.
        let mut elapsed = 0.0;
        let result = std::fs::read(path).map_err(|e| s::read_error(&e)).and_then(|bytes| {
            let t = Instant::now();
            let r = rep_core::parse(&bytes).map_err(|e| s::parse_error(&e));
            elapsed = t.elapsed().as_secs_f64() * 1000.0;
            r
        });
        let file_name = std::path::Path::new(path).file_name().map_or(path.into(), |n| n.to_string_lossy().into_owned());
        match result {
            Ok(bo) => {
                self.parse_ms = Some(elapsed);
                self.error = None;
                self.scroll = 0.0;
                self.scroll_target = 0.0;
                self.frames = 0;
                // Filters are kept between replays; visible players are not.
                self.options.visible = [true; 8];
                unsafe {
                    let _ = SetWindowTextW(self.hwnd, &HSTRING::from(s::window_title(&file_name)));
                }
                self.doc = Some(Doc { bo, file_name });
            }
            Err(e) => {
                self.doc = None;
                self.error = Some(s::file_error(&file_name, &e));
            }
        }
        self.relayout();
    }

    /// Requests a repaint.
    pub fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    /// Physical pixels per logical pixel.
    fn scale(&self) -> f32 {
        unsafe { GetDpiForWindow(self.hwnd) }.max(96) as f32 / 96.0
    }

    /// Client area size, in logical pixels.
    pub fn logical_size(&self) -> (f32, f32) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
        }
        let s = self.scale();
        ((rc.right - rc.left) as f32 / s, (rc.bottom - rc.top) as f32 / s)
    }

    /// Recomputes the layout after a change of replay, filters, zoom or size.
    pub fn relayout(&mut self) {
        let (w, h) = self.logical_size();
        let doc = self.doc.as_ref().map(|d| &d.bo);
        self.layout = doc.map_or_else(Layout::empty, |d| layout::build(d, &self.options, w - view::SCROLLBAR_W));
        self.buttons = view::toolbar(&self.gfx, doc, &self.options, w);
        // Card texts near the view are laid out now; the rest after the next frame.
        if let Some(d) = doc {
            let view_h = view::viewport_height(h);
            view::prewarm(&self.gfx, d, &self.layout, Some((self.scroll - view_h, self.scroll + view_h * 2.0)));
            self.prewarm_pending = true;
        }
        let max = self.max_scroll(h);
        self.scroll = self.scroll.clamp(0.0, max);
        self.scroll_target = self.scroll_target.clamp(0.0, max);
        self.update_hover();
        self.invalidate();
    }

    /// Largest scroll offset for a window height.
    pub fn max_scroll(&self, height: f32) -> f32 {
        (self.layout.height - view::viewport_height(height)).max(0.0)
    }

    /// Scrolls with an animation (wheel, keyboard) or at once (thumb drag).
    pub fn scroll_to(&mut self, target: f32, animate: bool) {
        let (_, h) = self.logical_size();
        let target = target.clamp(0.0, self.max_scroll(h));
        if animate {
            if self.scroll == self.scroll_target {
                // Starting a new animation: pretend one frame has passed.
                self.last_tick = Instant::now() - Duration::from_millis(16);
            }
            self.scroll_target = target;
        } else {
            self.scroll = target;
            self.scroll_target = target;
            self.update_hover();
        }
        self.invalidate();
    }

    /// Scrolls by `delta` logical pixels from the current animation target.
    pub fn scroll_by(&mut self, delta: f32) {
        self.scroll_to(self.scroll_target + delta, true);
    }

    /// Recomputes what is under the pointer and repaints if it changed.
    pub fn update_hover(&mut self) {
        let (w, h) = self.logical_size();
        let (x, y) = self.mouse;
        let on_button = self.buttons.iter().position(|b| x >= b.r.left && x <= b.r.right && y >= b.r.top && y <= b.r.bottom);
        let on_scrollbar = x >= w - view::SCROLLBAR_W && y > view::HEADER_H && y < h - view::FOOTER_H && self.max_scroll(h) > 0.0;
        let hover = if let Some(i) = on_button {
            Hover::Button(i)
        } else if on_scrollbar {
            Hover::Scrollbar
        } else if let Some(i) = view::card_at(&self.layout, self.scroll, x, y, h) {
            Hover::Card(i)
        } else {
            Hover::None
        };
        if hover != self.hover {
            self.hover = hover;
            self.invalidate();
        }
    }

    /// Changes the zoom, keeping the moment under `anchor_y` (or the centre of
    /// the view) in place.
    pub fn set_zoom(&mut self, zoom: f32, anchor_y: Option<f32>) {
        let zoom = zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        if (zoom - self.options.zoom).abs() < 1e-4 {
            return;
        }
        let (_, h) = self.logical_size();
        let ay = anchor_y.unwrap_or(view::HEADER_H + view::viewport_height(h) / 2.0) - view::HEADER_H;
        let frame = self.layout.frame_at(ay + self.scroll);
        self.options.zoom = zoom;
        self.relayout();
        if let Some(y) = frame.and_then(|f| self.layout.y_of_frame(f)) {
            self.scroll_to(y - ay, false);
        }
    }

    /// Runs a toolbar action. `solo` (Ctrl held) keeps only the chosen filter
    /// or player.
    pub fn apply(&mut self, a: Action, solo: bool) {
        let o = &mut self.options;
        match a {
            Action::View(m) => o.mode = m,
            Action::Toggle(f) if solo && f != Filter::Cancelled => {
                o.workers = f == Filter::Workers;
                o.units = f == Filter::Units;
                o.buildings = f == Filter::Buildings;
                o.research = f == Filter::Research;
            }
            Action::Toggle(Filter::Workers) => o.workers = !o.workers,
            Action::Toggle(Filter::Units) => o.units = !o.units,
            Action::Toggle(Filter::Buildings) => o.buildings = !o.buildings,
            Action::Toggle(Filter::Research) => o.research = !o.research,
            Action::Toggle(Filter::Cancelled) => o.cancelled = !o.cancelled,
            Action::TimeLimit => {
                let i = view::TIME_LIMITS.iter().position(|&t| t == o.time_limit).unwrap_or(0);
                o.time_limit = view::TIME_LIMITS[(i + 1) % view::TIME_LIMITS.len()];
            }
            Action::ZoomIn => return self.set_zoom(self.options.zoom * ZOOM_STEP, None),
            Action::ZoomOut => return self.set_zoom(self.options.zoom / ZOOM_STEP, None),
            Action::ZoomReset => return self.set_zoom(1.0, None),
            Action::Player(i) => {
                let n = self.doc.as_ref().map_or(0, |d| d.bo.players.len().min(8));
                if i < n {
                    if solo {
                        o.visible = [false; 8];
                        o.visible[i] = true;
                    } else {
                        // At least one player always stays visible.
                        let others = (0..n).filter(|&j| j != i && o.visible[j]).count();
                        if !o.visible[i] || others > 0 {
                            o.visible[i] = !o.visible[i];
                        }
                    }
                }
            }
        }
        self.relayout();
    }

    /// Texts of the status bar: hints on the left, timings on the right.
    fn status(&self) -> (String, String) {
        let mut left = String::new();
        let mut right = Vec::new();
        if let Some(doc) = &self.doc {
            left += &s::element_count(self.layout.cards.len());
            left += s::SEP;
            if self.options.mode == ViewMode::Common && self.layout.mode == ViewMode::Separate {
                left += s::tr().hint_common_needs_two;
            } else if doc.bo.players.is_empty() {
                left += s::tr().hint_no_players;
            } else if !doc.bo.is_1v1() {
                left += &s::hint_not_1v1(doc.bo.players.len());
            } else {
                left += s::tr().hint_controls;
            }
            if self.frames >= WARMUP_FRAMES {
                right.push(s::draw_time(self.frame_ms));
            }
            right.push(s::parse_time(self.parse_ms.unwrap_or(0.0)));
        }
        if let Some(ms) = self.startup_ms {
            right.push(s::startup_time(ms));
        }
        (left, right.join(s::SEP))
    }

    /// Draws one frame. `sync` = 1 waits for the monitor; 0 is for benchmarks.
    /// Returns `false` if nothing could be drawn.
    pub fn render(&mut self, sync: u32) -> bool {
        let (w, h) = self.logical_size();
        // Advance the scroll animation (exponential smoothing).
        let now = Instant::now();
        let dt = (now - self.last_tick).as_secs_f32().min(0.05);
        self.last_tick = now;
        let animating = (self.scroll_target - self.scroll).abs() > 0.5;
        if animating {
            self.scroll += (self.scroll_target - self.scroll) * (1.0 - (-dt * SCROLL_SMOOTHING).exp());
            self.update_hover();
        } else {
            self.scroll = self.scroll_target;
        }

        if self.gfx.ensure_surface(self.hwnd).is_err() {
            return false;
        }
        let (left, right) = self.status();
        let Some(painter) = self.gfx.painter() else { return false };
        let surface = painter.s;
        let scale = self.scale();
        let state = view::ViewState {
            doc: self.doc.as_ref().map(|d| &d.bo),
            layout: &self.layout,
            options: &self.options,
            buttons: &self.buttons,
            file_name: self.doc.as_ref().map_or("", |d| d.file_name.as_str()),
            error: self.error.as_deref(),
            // Aligned to physical pixels: sharp text, and glyphs reusable across frames.
            scroll: (self.scroll * scale).round() / scale,
            hover: self.hover,
            dragging: self.drag.is_some(),
            mouse: self.mouse,
            status_left: &left,
            status_right: &right,
        };
        let t = Instant::now();
        let result = unsafe {
            surface.target.BeginDraw();
            surface.target.Clear(Some(&gfx::rgba(theme::BG, 1.0)));
            view::paint(&painter, &self.gfx, &state, w, h);
            let issued = t.elapsed().as_secs_f64() * 1000.0;
            let r = surface.target.EndDraw(None, None);
            self.frame_ms = t.elapsed().as_secs_f64() * 1000.0;
            let r = r.and_then(|_| surface.present(sync));
            let total = t.elapsed().as_secs_f64() * 1000.0;
            self.prof = [issued, self.frame_ms - issued, total - self.frame_ms];
            self.frames += 1;
            r
        };
        // Device lost (driver restarted, etc.): recreate it on the next paint.
        if let Err(e) = result
            && [D2DERR_RECREATE_TARGET, DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET].contains(&e.code())
        {
            self.gfx.discard_surface();
            self.invalidate();
            return false;
        }
        if animating {
            self.invalidate();
        }
        true
    }

    /// Handles `WM_PAINT`: draws, records the start-up time after the first
    /// frame, and finishes laying out the card texts.
    pub fn paint(&mut self) {
        let first = self.startup_ms.is_none();
        let drawn = self.render(1);
        if drawn && first {
            let ms = self.started.elapsed().as_secs_f64() * 1000.0;
            self.startup_ms = Some(ms);
            // Automated measurement (scripts/measure.ps1) appends it to a file.
            if let Some(path) = std::env::var_os("BO_STARTUP_LOG") {
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                    let _ = writeln!(f, "{ms:.1}");
                }
            }
            // Repaint once to show the measured start-up time.
            self.invalidate();
        }
        if drawn {
            self.finish_prewarm();
        }
    }

    /// Lays out the remaining card texts, if any are pending.
    pub fn finish_prewarm(&mut self) {
        if std::mem::take(&mut self.prewarm_pending)
            && let Some(d) = &self.doc
        {
            view::prewarm(&self.gfx, &d.bo, &self.layout, None);
        }
    }

    pub fn on_mouse_move(&mut self, x: f32, y: f32) {
        self.mouse = (x, y);
        if !self.tracking_mouse {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            self.tracking_mouse = unsafe { TrackMouseEvent(&mut tme) }.is_ok();
        }
        if let Some((y0, s0)) = self.drag {
            let (w, h) = self.logical_size();
            if let Some(t) = view::scroll_thumb(self.layout.height, self.scroll, w, h) {
                let track = view::viewport_height(h) - 8.0 - (t.bottom - t.top);
                let per_px = self.max_scroll(h) / track.max(1.0);
                self.scroll_to(s0 + (y - y0) * per_px, false);
            }
            return;
        }
        self.update_hover();
        // The tooltip follows the pointer.
        if matches!(self.hover, Hover::Card(_)) {
            self.invalidate();
        }
    }

    pub fn on_mouse_leave(&mut self) {
        self.tracking_mouse = false;
        if self.drag.is_none() {
            self.mouse = (-1.0, -1.0);
            self.update_hover();
        }
    }

    pub fn on_mouse_down(&mut self, x: f32, y: f32, ctrl: bool) {
        self.mouse = (x, y);
        self.update_hover();
        let (w, h) = self.logical_size();
        match self.hover {
            Hover::Button(i) => {
                let a = self.buttons[i].action;
                self.apply(a, ctrl);
            }
            Hover::Scrollbar => {
                if let Some(t) = view::scroll_thumb(self.layout.height, self.scroll, w, h) {
                    if y >= t.top && y <= t.bottom {
                        self.drag = Some((y, self.scroll));
                        unsafe { SetCapture(self.hwnd) };
                        self.invalidate();
                    } else {
                        // Click on the track: move one page towards the pointer.
                        let page = view::viewport_height(h) * 0.9;
                        self.scroll_by(if y < t.top { -page } else { page });
                    }
                }
            }
            _ => {}
        }
    }

    pub fn on_mouse_up(&mut self) {
        if self.drag.take().is_some() {
            unsafe {
                let _ = ReleaseCapture();
            }
            self.update_hover();
            self.invalidate();
        }
    }

    /// Mouse wheel: scrolls, or zooms around the pointer with Ctrl.
    pub fn on_wheel(&mut self, notches: f32, y: f32, ctrl: bool) {
        if ctrl {
            self.set_zoom(self.options.zoom * ZOOM_STEP.powf(notches), Some(y));
        } else {
            self.scroll_by(-notches * 120.0);
        }
    }

    /// Keyboard shortcuts (Ctrl+O is handled by the window procedure).
    pub fn on_key(&mut self, key: u16, ctrl: bool) {
        let (_, h) = self.logical_size();
        let page = view::viewport_height(h) * 0.9;
        match VIRTUAL_KEY(key) {
            _ if ctrl => {}
            VK_NEXT | VK_SPACE => self.scroll_by(page),
            VK_PRIOR => self.scroll_by(-page),
            VK_DOWN => self.scroll_by(ARROW_STEP),
            VK_UP => self.scroll_by(-ARROW_STEP),
            VK_HOME => self.scroll_to(0.0, true),
            VK_END => self.scroll_to(f32::MAX, true),
            VK_OEM_PLUS | VK_ADD => self.apply(Action::ZoomIn, false),
            VK_OEM_MINUS | VK_SUBTRACT => self.apply(Action::ZoomOut, false),
            VK_0 | VK_NUMPAD0 => self.apply(Action::ZoomReset, false),
            VK_V => {
                let m = if self.options.mode == ViewMode::Common { ViewMode::Separate } else { ViewMode::Common };
                self.apply(Action::View(m), false);
            }
            VK_W => self.apply(Action::Toggle(Filter::Workers), false),
            VK_U => self.apply(Action::Toggle(Filter::Units), false),
            VK_B => self.apply(Action::Toggle(Filter::Buildings), false),
            VK_R => self.apply(Action::Toggle(Filter::Research), false),
            VK_C => self.apply(Action::Toggle(Filter::Cancelled), false),
            VK_T => self.apply(Action::TimeLimit, false),
            _ if (VK_1.0..=VK_8.0).contains(&key) => self.apply(Action::Player((key - VK_1.0) as usize), false),
            _ => {}
        }
    }
}
