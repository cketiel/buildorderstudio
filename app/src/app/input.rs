//! The mouse and the keyboard.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY, VK_0, VK_1, VK_8, VK_ADD, VK_B, VK_C, VK_D,
    VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_F, VK_F1, VK_F4, VK_F5, VK_HOME, VK_LEFT, VK_N, VK_NEXT, VK_NUMPAD0, VK_O, VK_OEM_MINUS,
    VK_OEM_PLUS, VK_P, VK_PRIOR, VK_R, VK_RETURN, VK_RIGHT, VK_S, VK_SPACE, VK_SUBTRACT, VK_T, VK_TAB, VK_U, VK_UP, VK_V, VK_W, VK_Y, VK_Z,
};

use crate::document::editing::FieldKey;
use crate::platform::launch;
use crate::settings::Panel;
use crate::strings as s;
use crate::ui::editor;
use crate::ui::explorer::{self, Kind};
use crate::ui::layout::{Orientation, ViewMode};
use crate::ui::map_view::{self, Face, Key};
use crate::ui::menu::Command;
use crate::ui::shell::{self, DetailButton, Hit, SideButton, StartItem};
use crate::ui::view::{self, Action, Filter, Hover};

use super::{ARROW_STEP, App, Deferred, Drag, Focus, ZOOM_STEP, contains};

impl App {
    pub(crate) fn on_mouse_move(&mut self, x: f32, y: f32) {
        self.mouse = (x, y);
        if shell::race_hover_changed(self.mouse) {
            self.invalidate();
        }
        if self.dialog.is_some() {
            return self.dialog_mouse_move(x, y);
        }
        if !self.tracking_mouse {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            // SAFETY: `tme` is a local filled for our window.
            self.tracking_mouse = unsafe { TrackMouseEvent(&raw mut tme) }.is_ok();
        }
        match self.drag {
            Some(Drag::Thumb(a0, s0)) => {
                let (w, h) = self.viewer_size();
                let (vx, vy) = self.viewer_mouse();
                let l = &self.layout;
                if let Some(t) = view::scroll_thumb(l, self.scroll, w, h) {
                    let size = if l.horizontal { t.right - t.left } else { t.bottom - t.top };
                    let track = view::viewport_len(l, w, h) - 8.0 - size;
                    let per_px = self.max_scroll() / track.max(1.0);
                    let a = view::along(l, vx, vy);
                    self.scroll_to(s0 + (a - a0) * per_px, false);
                }
                return;
            }
            Some(Drag::EditorThumb(y0, s0)) => {
                if let (Some(r), Some(th)) = (self.shell.editor, self.editor_rects.thumb) {
                    let view_h = r.bottom - r.top;
                    let track = view_h - (th.bottom - th.top);
                    let content = self.editor_rects.content_h;
                    self.editor.scroll = (s0 + (y - y0) * (content - view_h) / track.max(1.0)).max(0.0);
                    self.layout_editor();
                    self.invalidate();
                }
                return;
            }
            Some(Drag::TreeThumb(y0, s0)) => {
                let tr = self.shell.tree;
                let view_h = tr.bottom - tr.top;
                let (rows, scroll) = self.list_metrics();
                let content = rows as f32 * explorer::ROW_H;
                if let Some(th) = shell::tree_thumb(&self.shell, rows, scroll) {
                    let track = view_h - (th.bottom - th.top);
                    let value = s0 + (y - y0) * (content - view_h) / track.max(1.0);
                    if self.settings.panel == Panel::Explorer {
                        self.explorer.scroll = value;
                        self.explorer.clamp_scroll(view_h);
                    } else {
                        self.library.scroll = value;
                        self.library.clamp_scroll(view_h);
                    }
                    self.invalidate();
                }
                return;
            }
            Some(Drag::MapsThumb(y0, from)) => return self.drag_maps(y0, from),
            Some(Drag::MapsPan(last)) => return self.pan_sheet(last),
            Some(Drag::PlayersThumb { from }) => return self.drag_players(from),
            Some(Drag::Splitter(x0, w0)) => {
                let (w, _) = self.logical_size();
                self.settings.sidebar_w = (w0 + x - x0).clamp(shell::SIDEBAR_MIN, shell::max_sidebar(w));
                self.relayout();
                return;
            }
            Some(Drag::EditorSplitter(x0, w0)) => {
                let (w, _) = self.logical_size();
                // Dragging left widens the editor.
                self.settings.editor_w = (w0 - (x - x0)).clamp(shell::EDITOR_MIN, shell::max_editor(w));
                self.relayout();
                return;
            }
            Some(Drag::Pan { last, moved }) => return self.pan(last, moved),
            Some(Drag::Seek) => return self.seek_to_mouse(),
            Some(Drag::Step(event, a0)) => {
                let (vx, vy) = self.viewer_mouse();
                let a = view::along(&self.layout, vx, vy);
                if self.drop.is_some() || (a - a0).abs() > 5.0 {
                    let t = view::t_at(&self.layout, self.scroll, vx, vy);
                    let frame = self.layout.frame_at(t).unwrap_or(0);
                    let blocked = self.move_blocked(event, frame);
                    self.drop = Some(view::Drop { event, t, frame, blocked });
                    self.invalidate();
                }
                return;
            }
            None => {}
        }
        self.update_hover();
        // Tooltips follow the pointer.
        if matches!(self.hover, Hover::Card(_))
            || self.shell_hover.and_then(shell::tooltip).is_some()
            || self.map_hover.is_some_and(map_view::Hit::is_button)
            || self.maps_hover.is_some_and(crate::ui::maps::Hit::is_button)
        {
            self.invalidate();
        }
    }

    pub(crate) fn on_mouse_leave(&mut self) {
        self.tracking_mouse = false;
        if self.drag.is_none() {
            self.mouse = (-1.0, -1.0);
            self.update_hover();
        }
    }

    /// Starts a drag that follows the pointer outside the window.
    pub(crate) fn start_drag(&mut self, d: Drag) {
        self.drag = Some(d);
        // SAFETY: `self.hwnd` is our window.
        unsafe { SetCapture(self.hwnd) };
        self.invalidate();
    }

    /// Left button press. Returns what the window must do afterwards.
    pub(crate) fn on_mouse_down(&mut self, x: f32, y: f32, ctrl: bool) -> Option<Deferred> {
        self.mouse = (x, y);
        if self.dialog.is_some() {
            return self.dialog_mouse_down(x, y);
        }
        self.update_hover();
        if let Some(h) = self.editor_hover {
            self.focus = Focus::Viewer;
            return self.editor_click(h, x, false);
        }
        if !self.commit_field() {
            return None;
        }
        if let Some(h) = self.shell_hover {
            if let (Hit::Tab(i) | Hit::TabMap(i), true) = (h, ctrl) {
                self.hide_card();
                self.show_half(i, Face::Both);
                return None;
            }
            return self.shell_click(h);
        }
        if let Some(h) = self.maps_hover {
            return self.maps_click(h);
        }
        if let Some(h) = self.players_hover {
            return self.players_click(h);
        }
        if let Some(h) = self.map_hover {
            self.focus = Focus::Viewer;
            self.map_click(h, ctrl);
            return None;
        }
        if !self.in_viewer() {
            return None;
        }
        self.focus = Focus::Viewer;
        if self.bo_doc().is_some() {
            match self.hover {
                Hover::Branch(i) => {
                    let id = self.branches().get(i).map(|b| b.id.clone());
                    self.show_variation(id);
                    return None;
                }
                Hover::Card(i) => {
                    let c = &self.layout.cards[i];
                    let (player, event) = (c.player, c.event);
                    // A card of the other player of the file makes it the one edited.
                    if let Some(d) = self.docs.get_mut(self.active)
                        && d.file.is_some()
                        && player < d.bo.players.len()
                        && d.side != player
                    {
                        self.editor.end();
                        d.side = player;
                        d.selected = None;
                    }
                    let side = self.docs.get(self.active).map_or(0, |d| d.side);
                    let step = (player == side).then_some(event);
                    self.select_step(step);
                    // The step can be dragged to another moment.
                    if let Some(event) = step {
                        let (vx, vy) = self.viewer_mouse();
                        self.start_drag(Drag::Step(event, view::along(&self.layout, vx, vy)));
                    }
                }
                Hover::None => self.select_step(None),
                _ => {}
            }
        } else if let Hover::Card(i) = self.hover {
            let c = &self.layout.cards[i];
            self.choose(Some(Key { player: c.player, event: Some(c.event) }));
        } else if self.hover == Hover::None {
            self.choose(None);
        }
        if matches!(self.hover, Hover::Card(_)) {
            self.look_at_chosen();
        }
        let (w, h) = self.viewer_size();
        match self.hover {
            Hover::Button(i) => match self.buttons[i].action {
                Action::Menu(m) => return Some(Deferred::Menu(m)),
                Action::Save => return self.save(),
                Action::SaveAs => self.open_save_dialog(None),
                Action::Print => self.open_range_dialog(true),
                Action::TimeLimit => self.open_range_dialog(false),
                Action::AddOpponent => self.open_players_dialog(true, None),
                Action::CloseVariation => self.show_variation(None),
                a => self.apply(a, ctrl),
            },
            Hover::Scrollbar => {
                let (vx, vy) = self.viewer_mouse();
                let l = &self.layout;
                if let Some(t) = view::scroll_thumb(l, self.scroll, w, h) {
                    let a = view::along(l, vx, vy);
                    let (start, end) = if l.horizontal { (t.left, t.right) } else { (t.top, t.bottom) };
                    if a >= start && a <= end {
                        self.start_drag(Drag::Thumb(a, self.scroll));
                    } else {
                        // Click on the track: move one page towards the pointer.
                        let page = view::viewport_len(l, w, h) * 0.9;
                        self.scroll_by(if a < start { -page } else { page });
                    }
                }
            }
            _ => self.invalidate(),
        }
        None
    }

    /// A click outside the viewer.
    pub(super) fn shell_click(&mut self, h: Hit) -> Option<Deferred> {
        match h {
            Hit::Menu(m) => return Some(Deferred::Menu(m)),
            Hit::Activity(p) => {
                // With a document over the Maps or Players space, its button brings the space back.
                let is_seen = !matches!(p, Panel::Maps | Panel::Players) || self.card_shown();
                if self.settings.sidebar_visible && self.settings.panel == p && is_seen {
                    self.toggle_sidebar();
                } else {
                    self.focus = Focus::Tree;
                    self.show_panel(p);
                }
            }
            Hit::SideButton(SideButton::ChangeFolder) => return Some(Deferred::PickFolder),
            Hit::SideButton(SideButton::Refresh) => self.refresh_explorer(),
            Hit::SideButton(SideButton::CollapseAll) => {
                self.explorer.collapse_all();
                self.update_details();
                self.relayout();
            }
            Hit::SideButton(SideButton::Hide) => self.toggle_sidebar(),
            Hit::SideButton(SideButton::StudyAdd) => return self.study_add(),
            Hit::SideButton(SideButton::StudyExport) => {
                if self.library.study.is_some() {
                    return Some(Deferred::StudyExportDialog);
                }
                self.set_notice(s::tr().study_none_open.into());
            }
            Hit::SideButton(SideButton::DbDownload) => self.db_download(),
            Hit::SideButton(SideButton::DbAddToStudy) => self.db_add_to_study(),
            Hit::SideButton(SideButton::DbAddMine) => self.db_add_mine(),
            Hit::SideButton(SideButton::DbSuggest) => self.db_suggest(),
            Hit::Search => {
                self.focus = Focus::Tree;
                self.search_focused = true;
                self.invalidate();
            }
            Hit::Row(r) if self.settings.panel != Panel::Explorer => self.list_click(r),
            Hit::Row(r) => {
                self.focus = Focus::Tree;
                self.explorer.select_row(r);
                // A click on a folder opens or closes it.
                if let Some(n) = self.explorer.selected
                    && self.explorer.node(n).kind == Kind::Folder
                {
                    self.explorer.toggle(n);
                }
                self.update_details();
                self.relayout();
            }
            Hit::TreeScrollbar => {
                let (rows, scroll) = self.list_metrics();
                if let Some(th) = shell::tree_thumb(&self.shell, rows, scroll) {
                    let y = self.mouse.1;
                    if y >= th.top && y <= th.bottom {
                        self.start_drag(Drag::TreeThumb(y, scroll));
                    } else {
                        let view_h = self.shell.tree.bottom - self.shell.tree.top;
                        let page = view_h * 0.9 * if y < th.top { -1.0 } else { 1.0 };
                        if self.settings.panel == Panel::Explorer {
                            self.explorer.scroll += page;
                            self.explorer.clamp_scroll(view_h);
                        } else {
                            self.library.scroll += page;
                            self.library.clamp_scroll(view_h);
                        }
                        self.invalidate();
                    }
                }
            }
            Hit::Splitter => self.start_drag(Drag::Splitter(self.mouse.0, self.settings.sidebar_w)),
            Hit::EditorSplitter => self.start_drag(Drag::EditorSplitter(self.mouse.0, self.settings.editor_w)),
            Hit::Tab(i) => {
                self.hide_card();
                self.show_half(i, Face::Timeline);
            }
            Hit::TabMap(i) => {
                self.hide_card();
                self.show_half(i, Face::Map);
            }
            Hit::SideBySide => self.toggle_both(),
            Hit::TabClose(i) => return self.request_close(i),
            Hit::Start(StartItem::NewBuildOrder) => self.open_players_dialog(false, None),
            Hit::Start(StartItem::OpenStudy) | Hit::SideButton(SideButton::StudyOpen) => return Some(Deferred::StudyOpenDialog),
            Hit::Start(StartItem::NewStudy) | Hit::SideButton(SideButton::StudyNew) => return self.command(Command::StudyNew),
            Hit::Start(StartItem::OpenReplay) => return Some(Deferred::OpenDialog),
            Hit::Start(_) => {
                self.focus = Focus::Tree;
                if self.explorer.selected.is_none() {
                    self.explorer.select_row(0);
                    self.update_details();
                }
                self.show_panel(Panel::Explorer);
            }
            Hit::Recent(i) => return self.command(Command::Recent(i)),
            Hit::Details(b) => {
                if let Some(p) = self.details_path() {
                    match b {
                        DetailButton::Open => self.open(&p.to_string_lossy()),
                        DetailButton::NewWindow => launch::open_in_new_window(&p),
                    }
                }
            }
        }
        None
    }

    /// Double click: opens the file of a tree row.
    pub(crate) fn on_double_click(&mut self, x: f32, y: f32) {
        self.mouse = (x, y);
        if self.dialog.is_some() {
            return;
        }
        self.update_hover();
        // In the editor a quick second click counts as a click (adding the
        // same item twice), and selects all the text of a field.
        if let Some(h) = self.editor_hover {
            if matches!(h, editor::Hit::Field(f) if self.editor.focus == Some(f)) {
                self.editor.anchor = 0;
                self.editor.caret = self.editor.text.len();
                self.invalidate();
            } else {
                self.editor_click(h, x, false);
            }
            return;
        }
        // The first click has changed what is under the pointer.
        if self.maps_hover.is_some() && self.maps.has_turned {
            return;
        }
        if self.players_hover.is_some_and(|hit| !hit.repeats()) {
            return;
        }
        if self.map_hover.is_some() || self.maps_hover.is_some() || self.players_hover.is_some() {
            self.on_mouse_down(x, y, false);
            return;
        }
        // A second click on a card shows it on the map.
        if let Hover::Card(_) = self.hover {
            self.show_map(true);
            return;
        }
        if let Some(Hit::Row(r)) = self.shell_hover
            && self.settings.panel != Panel::Explorer
        {
            self.list_open(r);
            return;
        }
        if let Some(Hit::Row(r)) = self.shell_hover
            && let Some(&n) = self.explorer.rows.get(r)
            && self.explorer.node(n).kind != Kind::Folder
        {
            let path = self.explorer.node(n).path.clone();
            self.open(&path.to_string_lossy());
        }
    }

    /// Right click: over a place of a map, the trips leave from it.
    pub(crate) fn on_right_click(&mut self, x: f32, y: f32) {
        self.mouse = (x, y);
        if self.dialog.is_some() {
            return;
        }
        self.update_hover();
        if let Some(map_view::Hit::Distance(control)) = self.map_hover {
            if let Some(scene) = &self.scene {
                self.distances.pick_origin(control, scene);
            }
            self.layout_map();
            self.invalidate();
        }
        self.maps_right_click();
    }

    /// Middle click: closes a tab.
    pub(crate) fn on_middle_click(&mut self, x: f32, y: f32) -> Option<Deferred> {
        self.mouse = (x, y);
        if self.dialog.is_some() {
            return None;
        }
        self.update_hover();
        if let Some(Hit::Tab(i) | Hit::TabMap(i) | Hit::TabClose(i)) = self.shell_hover {
            return self.request_close(i);
        }
        None
    }

    pub(crate) fn on_mouse_up(&mut self) {
        if let Some(d) = self.drag.take() {
            // SAFETY: we hold the capture; releasing it has no other requirements.
            unsafe {
                let _ = ReleaseCapture();
            }
            if let Drag::Pan { moved: false, .. } = d {
                // A click beside the buildings.
                self.choose(None);
            }
            if let (Drag::Step(..), Some(drop)) = (d, self.drop.take()) {
                self.drop_step(drop.event, drop.frame);
            }
            if matches!(d, Drag::Splitter(..) | Drag::EditorSplitter(..)) {
                self.settings.save();
            }
            self.update_hover();
            self.invalidate();
        }
    }

    /// Mouse wheel: scrolls the tree or the viewer, or zooms around the
    /// pointer with Ctrl.
    pub(crate) fn on_wheel(&mut self, notches: f32, x: f32, y: f32, ctrl: bool) {
        self.mouse = (x, y);
        if self.dialog.is_some() {
            return;
        }
        if let Some(r) = self.shell.editor
            && contains(&r, x, y)
        {
            self.editor.scroll = (self.editor.scroll - notches * 60.0).max(0.0);
            self.layout_editor();
            self.update_hover();
            self.invalidate();
            return;
        }
        if self.maps_wheel(notches) || self.players_wheel(notches) {
            return;
        }
        if self.shell.sidebar.is_some() && contains(&self.shell.tree, x, y) {
            let view_h = self.shell.tree.bottom - self.shell.tree.top;
            if self.settings.panel == Panel::Explorer {
                self.explorer.scroll -= notches * 3.0 * explorer::ROW_H;
                self.explorer.clamp_scroll(view_h);
            } else {
                self.library.scroll -= notches * 3.0 * explorer::ROW_H;
                self.library.clamp_scroll(view_h);
            }
            self.update_hover();
            self.invalidate();
            return;
        }
        if self.map_hover.is_some() {
            return self.map_wheel(notches);
        }
        if !self.in_viewer() {
            return;
        }
        if ctrl {
            let (vx, vy) = self.viewer_mouse();
            let anchor = view::along(&self.layout, vx, vy);
            self.set_zoom(self.options.zoom * ZOOM_STEP.powf(notches), Some(anchor));
        } else {
            self.scroll_by(-notches * 120.0);
        }
    }

    /// The window came back to the front: new replays may have appeared.
    pub(crate) fn on_activate(&mut self) {
        if self.explorer.exists() {
            let before = self.explorer.rows.len();
            self.explorer.refresh();
            if self.explorer.rows.len() != before {
                self.relayout();
            }
        }
    }

    /// Keyboard shortcuts. Returns what the window must do afterwards.
    pub(crate) fn on_key(&mut self, key: u16, ctrl: bool, shift: bool) -> Option<Deferred> {
        if self.dialog.is_some() {
            return self.dialog_key(key, ctrl, shift);
        }
        let k = VIRTUAL_KEY(key);
        // Letters typed in the search box are not shortcuts (they arrive as WM_CHAR).
        if self.search_focused && !ctrl && k != VK_F1 && k != VK_F5 {
            match self.settings.panel {
                Panel::Players if k == VK_RETURN => self.find_player(),
                Panel::Maps if k == VK_RETURN => self.mark_first_map(),
                _ => {}
            }
            return None;
        }
        match self.editor_key(k, ctrl, shift) {
            FieldKey::NotMine => {}
            FieldKey::Used => return None,
            FieldKey::Then(d) => return Some(d),
        }
        if ctrl && self.card_shown() {
            // These would act on a document that is not seen.
            match k {
                VK_W | VK_F4 | VK_TAB => {
                    self.hide_card();
                    return None;
                }
                VK_O | VK_N | VK_B => {}
                _ => return None,
            }
        }
        if ctrl {
            let c = match k {
                VK_Z => Command::Undo,
                VK_Y => Command::Redo,
                VK_O => Command::Open,
                VK_N => Command::New,
                VK_S if shift => Command::SaveAs,
                VK_S => Command::Save,
                VK_P => Command::Print,
                VK_W | VK_F4 => Command::Close,
                VK_B => Command::Explorer,
                VK_TAB if !self.docs.is_empty() => {
                    let n = self.docs.len();
                    self.activate(if shift { (self.active + n - 1) % n } else { (self.active + 1) % n });
                    return None;
                }
                _ => return None,
            };
            return self.command(c);
        }
        match k {
            VK_F1 => return self.command(Command::Shortcuts),
            VK_F4 if self.card_shown() => return None,
            VK_F4 => return self.command(Command::Editor),
            VK_F5 => return self.command(Command::Refresh),
            VK_DELETE if self.focus == Focus::Tree && self.settings.panel == Panel::Study && self.shell.sidebar.is_some() => {
                self.list_delete();
                return None;
            }
            VK_DELETE if self.bo_doc().is_some_and(|d| d.selected.is_some()) && self.focus == Focus::Viewer => {
                return self.command(Command::DeleteStep);
            }
            VK_ESCAPE if self.bo_doc().is_some_and(|d| d.selected.is_some()) && self.focus == Focus::Viewer => {
                self.select_step(None);
                return None;
            }
            _ => {}
        }
        if self.maps_key(k) || self.players_key(k) {
            return None;
        }
        let list = self.focus == Focus::Tree && self.shell.sidebar.is_some() && self.settings.panel != Panel::Explorer;
        if list {
            let lk = match k {
                VK_UP => explorer::Key::Up,
                VK_DOWN => explorer::Key::Down,
                VK_LEFT => explorer::Key::Left,
                VK_RIGHT => explorer::Key::Right,
                VK_HOME => explorer::Key::Home,
                VK_END => explorer::Key::End,
                VK_PRIOR => explorer::Key::PageUp,
                VK_NEXT => explorer::Key::PageDown,
                VK_RETURN => explorer::Key::Enter,
                VK_ESCAPE if self.doc().is_some() => {
                    self.focus = Focus::Viewer;
                    self.invalidate();
                    return None;
                }
                _ => return None,
            };
            self.list_key(lk);
            return None;
        }
        let tree = self.focus == Focus::Tree && self.shell.sidebar.is_some() && self.settings.panel == Panel::Explorer;
        if tree || self.doc().is_none() {
            let ek = match k {
                VK_UP => explorer::Key::Up,
                VK_DOWN => explorer::Key::Down,
                VK_LEFT => explorer::Key::Left,
                VK_RIGHT => explorer::Key::Right,
                VK_HOME => explorer::Key::Home,
                VK_END => explorer::Key::End,
                VK_PRIOR => explorer::Key::PageUp,
                VK_NEXT => explorer::Key::PageDown,
                VK_RETURN => explorer::Key::Enter,
                VK_ESCAPE if self.doc().is_some() => {
                    self.focus = Focus::Viewer;
                    self.invalidate();
                    return None;
                }
                _ => return None,
            };
            self.shell.sidebar?;
            self.focus = Focus::Tree;
            let view_h = self.shell.tree.bottom - self.shell.tree.top;
            let open = self.explorer.key(ek, view_h);
            self.update_details();
            self.relayout();
            if let Some(p) = open {
                self.open(&p.to_string_lossy());
            }
            return None;
        }
        if self.map_key(k) {
            return None;
        }
        let (w, h) = self.viewer_size();
        let page = view::viewport_len(&self.layout, w, h) * 0.9;
        match k {
            VK_NEXT | VK_SPACE => self.scroll_by(page),
            VK_PRIOR => self.scroll_by(-page),
            VK_DOWN | VK_RIGHT => self.scroll_by(ARROW_STEP),
            VK_UP | VK_LEFT => self.scroll_by(-ARROW_STEP),
            VK_HOME => self.scroll_to(0.0, true),
            VK_END => self.scroll_to(f32::MAX, true),
            VK_OEM_PLUS | VK_ADD => self.apply(Action::ZoomIn, false),
            VK_OEM_MINUS | VK_SUBTRACT => self.apply(Action::ZoomOut, false),
            VK_0 | VK_NUMPAD0 => self.apply(Action::ZoomReset, false),
            VK_V => {
                let m = if self.options.mode == ViewMode::Common { ViewMode::Separate } else { ViewMode::Common };
                self.apply(Action::View(m), false);
            }
            VK_O => {
                let shown = self.layout.mode == ViewMode::Common;
                let or = match self.options.orientation {
                    // From the columns, O brings back the common view as it was.
                    _ if !shown => self.options.orientation,
                    Orientation::Vertical => Orientation::Horizontal,
                    Orientation::Horizontal => Orientation::Vertical,
                };
                self.apply(Action::Orientation(or), false);
            }
            VK_D => self.apply(Action::Durations, false),
            VK_W => self.apply(Action::Toggle(Filter::Workers), false),
            VK_U => self.apply(Action::Toggle(Filter::Units), false),
            VK_B => self.apply(Action::Toggle(Filter::Buildings), false),
            VK_R => self.apply(Action::Toggle(Filter::Research), false),
            VK_C => self.apply(Action::Toggle(Filter::Cancelled), false),
            VK_F => self.apply(Action::Toggle(Filter::Failed), false),
            VK_T => self.open_range_dialog(false),
            _ if (VK_1.0..=VK_8.0).contains(&key) => self.apply(Action::Player((key - VK_1.0) as usize), false),
            _ => {}
        }
        None
    }
}
