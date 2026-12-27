//! Drawing a frame: the shell, the viewer, the editor and the dialogs.

use std::time::Instant;

use windows::Win32::Foundation::D2DERR_RECREATE_TARGET;
use windows::Win32::Graphics::Dxgi::{DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET};

use crate::platform::gfx;
use crate::strings as s;
use crate::ui::editor;
use crate::ui::explorer::Kind;
use crate::ui::layout::ViewMode;
use crate::ui::shell;
use crate::ui::theme;
use crate::ui::view;

use super::{App, Drag, Focus, SCROLL_SMOOTHING, WARMUP_FRAMES};

impl App {
    /// Texts of the status bar: hints on the left, timings on the right.
    pub(super) fn status(&self) -> (String, String) {
        let mut left = String::new();
        let mut right = Vec::new();
        if let Some(notice) = &self.notice {
            left += notice;
        } else if let Some(doc) = self.doc() {
            left += &s::element_count(self.layout.cards.len());
            left += s::SEP;
            if self.options.mode == ViewMode::Common && self.layout.mode == ViewMode::Separate {
                left += s::tr().hint_common_needs_two;
            } else if doc.bo.players.is_empty() {
                left += s::tr().hint_no_players;
            } else if !doc.bo.is_1v1() && doc.kind != Kind::BuildOrder {
                left += &s::hint_not_1v1(doc.bo.players.len());
            } else {
                left += s::tr().hint_controls;
            }
        } else {
            left += &self.explorer.root().display().to_string();
        }
        if self.doc().is_some() {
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
    pub(crate) fn render(&mut self, sync: u32) -> bool {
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
        let tabs = self.tabs();
        let db_summary = self.library.official_summary();
        let Some(painter) = self.gfx.painter() else { return false };
        let surface = painter.s;
        let scale = self.scale();
        let viewer = self.shell.viewer;
        let (vw, vh) = self.viewer_size();
        let branches = self.branches();
        let doc = self.docs.get(self.active);
        let state = view::ViewState {
            doc: doc.map(|d| &d.bo),
            layout: &self.layout,
            options: &self.options,
            buttons: &self.buttons,
            counts: &self.counts,
            ordinals: doc.map_or(&[], |d| d.ordinals.as_slice()),
            location: doc.map_or("", |d| d.location.as_str()),
            heading: doc.and_then(|d| d.heading.as_deref()),
            selected: doc.and_then(|d| Some((d.side, d.selected?))),
            // Aligned to physical pixels: sharp text, and glyphs reusable across frames.
            scroll: (self.scroll * scale).round() / scale,
            hover: self.hover,
            dragging: matches!(self.drag, Some(Drag::Thumb(..))),
            menu_open: self.menu_open.is_some(),
            mouse: self.viewer_mouse(),
            drop: self.drop.as_ref(),
            info: self.file_info(),
            branches: &branches,
        };
        let shell_state = shell::State {
            rects: &self.shell,
            explorer: &self.explorer,
            panel: self.settings.panel,
            hover: self.shell_hover,
            menu_open: self.menu_open,
            tree_focused: self.focus == Focus::Tree,
            tabs: &tabs,
            active_tab: self.active,
            details: self.details.as_ref(),
            recent: &self.settings.recent,
            replays_dir: self.explorer.root(),
            error: self.error.as_deref(),
            dragging_splitter: matches!(self.drag, Some(Drag::Splitter(..))),
            dragging_editor_splitter: matches!(self.drag, Some(Drag::EditorSplitter(..))),
            mouse: self.mouse,
            status_left: &left,
            status_right: &right,
            list: &self.library.rows,
            list_scroll: self.library.scroll,
            list_selected: self.library.selected,
            search: &self.library.search,
            search_focused: self.search_focused,
            study_open: self.library.study.is_some(),
            db_summary: &db_summary,
        };
        let t = Instant::now();
        // SAFETY: the surface is ours; every `BeginDraw` here is paired with its `EndDraw`.
        let result = unsafe {
            surface.target.BeginDraw();
            surface.target.Clear(Some(&gfx::rgba(theme::BG, 1.0)));
            shell::clear_race_icons();
            if doc.is_some() {
                // The viewer draws in its own coordinates, clipped to its area.
                painter.clip(viewer);
                painter.translate(viewer.left, viewer.top);
                view::paint(&painter, &self.gfx, &state, vw, vh);
                painter.reset_transform();
                painter.unclip();
            }
            shell::paint(&painter, &self.gfx, &shell_state, w, h);
            if self.shell.editor.is_some()
                && let Some(d) = doc
            {
                let view = crate::document::editing::edited_side(d);
                editor::paint(
                    &painter,
                    &self.gfx,
                    &self.editor_rects,
                    editor::Edited { side: view.as_deref(), file: d.file.as_ref(), step: d.selected },
                    &self.editor,
                    self.editor_hover,
                );
            }
            if let Some(dlg) = &self.dialog {
                // Only the dialog's own icons can be pointed at.
                shell::clear_race_icons();
                dlg.paint(&painter, &self.gfx, w, h, self.dialog_hover);
            }
            shell::paint_race_tip(&painter, &self.gfx, self.mouse);
            let issued = t.elapsed().as_secs_f64() * 1000.0;
            let r = surface.target.EndDraw(None, None);
            self.frame_ms = t.elapsed().as_secs_f64() * 1000.0;
            let r = r.and_then(|()| surface.present(sync));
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
    pub(crate) fn paint(&mut self) {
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
    pub(crate) fn finish_prewarm(&mut self) {
        if std::mem::take(&mut self.prewarm_pending)
            && let Some(d) = self.docs.get(self.active)
        {
            view::prewarm(&self.gfx, &d.bo, &self.layout, None);
        }
    }
}
