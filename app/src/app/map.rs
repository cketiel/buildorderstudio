//! The big map of the active document: showing it, moving it, and the moment and the building it shares with
//! the timeline.

use std::time::{Duration, Instant};

use replay::build_order::MS_PER_FRAME;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_0, VK_1, VK_8, VK_ADD, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_M, VK_NEXT, VK_NUMPAD0, VK_OEM_MINUS,
    VK_OEM_PLUS, VK_PRIOR, VK_RIGHT, VK_SPACE, VK_SUBTRACT, VK_UP,
};

use crate::document::scene;
use crate::platform::gfx::{Painter, rgba};
use crate::strings as s;
use crate::ui::explorer::Kind;
use crate::ui::layout::ViewMode;
use crate::ui::map_view::{self, Face, Hit, Input, Key, Scene, Shown};
use crate::ui::shell::VIEWER_MIN;
use crate::ui::theme::MUTED;
use crate::ui::view::{self, Action, centered};

use super::{App, Doc, Drag, contains};

/// Zoom of the map for one notch of the wheel, one key press or one click.
pub(super) const MAP_ZOOM_STEP: f32 = 1.3;
/// Frames of an arrow key press (5 seconds) and of Page Up or Page Down (30 seconds).
const STEP: f32 = 5000.0 / MS_PER_FRAME as f32;
const PAGE: f32 = 30_000.0 / MS_PER_FRAME as f32;
/// How far the up and down keys move the map, and how far the pointer goes before a press is a drag.
const PAN_KEY: f32 = 80.0;
const DRAG_FROM: f32 = 4.0;
/// The longest step of the playback: after a pause of the window it goes on, it does not jump.
const LONGEST_TICK: Duration = Duration::from_millis(250);
/// Rows a notch of the wheel moves the list, in pixels.
const LIST_STEP: f32 = 84.0;

/// What is chosen: a step, or the building a player starts with.
fn chosen(d: &Doc) -> Option<Key> {
    match (d.selected, d.map_state.hall) {
        (Some(event), _) => Some(Key { player: d.side, event: Some(event) }),
        (None, Some(player)) => Some(Key { player, event: None }),
        (None, None) => None,
    }
}

impl App {
    fn map_input<'a>(&'a self, d: &'a Doc, scene: &'a Scene) -> Input<'a> {
        Input {
            scene,
            state: &d.map_state,
            visible: self.options.visible,
            layers: self.map_layers,
            distances: self.distances,
            chosen: chosen(d),
        }
    }

    /// The half of the active document that is shown.
    pub(crate) fn face(&self) -> Face {
        self.doc().map_or(Face::Timeline, |d| d.map_state.face)
    }

    /// Whether the active document is a map without a game.
    pub(super) fn is_map_file(&self) -> bool {
        self.doc().is_some_and(|d| d.kind == Kind::Map)
    }

    /// The moment the map shows.
    pub(super) fn map_frame(&self) -> u32 {
        self.doc().map_or(0, |d| d.map_state.frame())
    }

    /// Whether the editor has room next to the map. A replay is not edited: its panel gives way.
    pub(super) fn editor_beside_map(&self, width: f32) -> bool {
        let sidebar = if self.settings.sidebar_visible { self.settings.sidebar_w } else { 0.0 };
        match self.face() {
            Face::Timeline => true,
            Face::Map => self.bo_doc().is_some() && width - sidebar - self.settings.editor_w >= VIEWER_MIN,
            Face::Both => self.bo_doc().is_some() && width - sidebar - self.settings.editor_w >= 3.0 * VIEWER_MIN,
        }
    }

    /// Works out again what the map shows, after a change of the document or of what is on screen.
    pub(super) fn rebuild_scene(&mut self) {
        if self.card_shown() {
            self.scene = None;
            self.layout_map();
            return;
        }
        self.scene =
            self.docs.get(self.active).filter(|d| d.map_state.face.has_map()).and_then(|d| scene::of(d, &self.editor.map, &self.numbers));
        if let Some(scene) = &self.scene {
            let buildings = scene.buildings.iter().map(|b| b.site.building);
            let units = scene.units.iter().map(|u| u.kind);
            let kinds = scene.terrain.neutrals().iter().map(|n| n.kind).chain(buildings).chain(units);
            self.art.want(self.hwnd, &scene.terrain, kinds);
        } else if !self.docs.iter().any(|d| d.map_state.face.has_map()) {
            self.art.forget_ground();
            if let Some(surface) = &self.gfx.surface {
                surface.drop_pictures();
            }
        }
        self.layout_map();
    }

    /// Places the parts of the map view for the moment shown.
    pub(super) fn layout_map(&mut self) {
        let (Some(area), Some(scene), Some(d)) = (self.shell.map, &self.scene, self.doc()) else {
            self.map_rects = map_view::Rects::default();
            return;
        };
        let rects = map_view::layout(&self.gfx, area, &self.map_input(d, scene));
        if let Some(d) = self.docs.get_mut(self.active) {
            d.map_state.list_scroll = d.map_state.list_scroll.clamp(0.0, rects.max_list_scroll());
        }
        self.map_rects = rects;
    }

    /// What is under the pointer in the map view.
    pub(super) fn map_hit(&self) -> Option<Hit> {
        let (scene, d) = (self.scene.as_ref()?, self.doc()?);
        map_view::hit(&self.gfx, &self.map_rects, &self.map_input(d, scene), self.mouse.0, self.mouse.1)
    }

    pub(super) fn paint_map(&self, p: &Painter<'_>) {
        let (Some(area), Some(d)) = (self.shell.map, self.doc()) else { return };
        let Some(scene) = &self.scene else {
            centered(p, &self.gfx, s::tr().plan_no_ground, &self.gfx.fonts.body, area, rgba(MUTED, 1.0));
            return;
        };
        let shown = Shown {
            scene,
            state: &d.map_state,
            rects: &self.map_rects,
            layers: self.map_layers,
            distances: self.distances,
            visible: self.options.visible,
            chosen: chosen(d),
            hover: self.map_hover.filter(|_| self.drag.is_none() || matches!(self.drag, Some(Drag::Seek))),
            mouse: self.mouse,
            art: &self.art,
        };
        map_view::paint(p, &self.gfx, &shown);
    }

    // --- Halves -----------------------------------------------------------------

    /// Shows a half of a tab, or both.
    pub(super) fn show_half(&mut self, tab: usize, face: Face) {
        self.activate(tab);
        self.set_face(face);
    }

    /// Shows both halves, or only the map again.
    pub(super) fn toggle_both(&mut self) {
        self.set_face(if self.face() == Face::Both { Face::Map } else { Face::Both });
    }

    /// Shows the map; `at_chosen` looks at the building chosen.
    pub(crate) fn show_map(&mut self, at_chosen: bool) {
        if !self.face().has_map() {
            self.set_face(Face::Map);
        }
        if at_chosen {
            self.look_at_chosen();
        }
    }

    /// Changes the half shown. The moment goes with it, and so does what is chosen.
    fn set_face(&mut self, face: Face) {
        let Some(d) = self.docs.get(self.active) else { return };
        let before = d.map_state.face;
        // A map file has no timeline.
        if before == face || d.kind == Kind::Map || (face.has_map() && !scene::has_map(d)) {
            return;
        }
        self.commit_field();
        if before == Face::Timeline {
            self.take_moment();
        }
        if let Some(d) = self.docs.get_mut(self.active) {
            d.map_state.face = face;
            d.map_state.playing &= face.has_map();
        }
        self.relayout();
        if face.has_map() {
            self.look_at_chosen();
        }
        if face.has_timeline() {
            if self.doc().is_some_and(|d| d.selected.is_some()) {
                self.scroll_to_selected();
            } else {
                self.follow_moment();
            }
            let scroll = self.scroll_target;
            if let Some(d) = self.docs.get_mut(self.active) {
                d.map_state.taken_at = Some(scroll);
            }
        }
    }

    /// Takes the moment in the middle of the timeline, unless it is where the map left it.
    fn take_moment(&mut self) {
        let (w, h) = self.viewer_size();
        let middle = self.scroll_target + view::viewport_len(&self.layout, w, h) / 2.0;
        let frame = self.layout.frame_at(middle);
        let scroll = self.scroll_target;
        if let (Some(d), Some(frame)) = (self.docs.get_mut(self.active), frame)
            && d.map_state.taken_at != Some(scroll)
        {
            d.map_state.moment = frame as f32;
            d.map_state.taken_at = Some(scroll);
        }
    }

    /// Scrolls the timeline to the moment of the map, in its middle.
    fn follow_moment(&mut self) {
        if !self.face().has_timeline() || self.layout.mode != ViewMode::Common {
            return;
        }
        let last = self.layout.knots.last().map_or(0, |k| k.0);
        if let Some(t) = self.layout.t_of_frame(self.map_frame().min(last)) {
            let (w, h) = self.viewer_size();
            self.scroll_to(t - view::viewport_len(&self.layout, w, h) / 2.0, false);
        }
    }

    // --- What is chosen -----------------------------------------------------------

    /// Chooses an event of a player, or the building the player starts with; `None` chooses nothing.
    pub(super) fn choose(&mut self, what: Option<Key>) {
        self.commit_field();
        let Some(d) = self.docs.get_mut(self.active) else { return };
        let side = what.map_or(d.side, |key| key.player);
        if d.side != side {
            self.editor.end();
            d.side = side;
        }
        d.selected = what.and_then(|key| key.event);
        d.map_state.hall = what.filter(|key| key.event.is_none()).map(|key| key.player);
        self.layout_editor();
        self.layout_map();
        self.invalidate();
    }

    /// Brings what is chosen into the map: near, and at a moment it is there.
    pub(super) fn look_at_chosen(&mut self) {
        let (Some(scene), Some(d)) = (&self.scene, self.docs.get_mut(self.active)) else { return };
        let Some(key) = chosen(d) else { return };
        let frame = d.map_state.frame();
        let center = if let Some(building) = scene.building_of(key, frame) {
            let site = &building.site;
            if !site.is_there(frame) {
                let last = site.until.map_or(scene.end, |until| until.saturating_sub(1));
                d.map_state.moment = site.done.min(last).max(site.from) as f32;
            }
            building.footprint().center()
        } else if let Some(unit) = scene.unit_of(key) {
            d.map_state.moment = frame.max(unit.done) as f32;
            unit.point()
        } else if let Some(trip) = scene.trip_of(key) {
            let frame = frame.max(trip.left);
            d.map_state.moment = frame as f32;
            let Some(place) = Scene::scout_place(trip, frame, Some(key)) else { return };
            place
        } else {
            return;
        };
        d.map_state.camera.look_at(center, self.map_rects.canvas, &scene.terrain);
        self.layout_map();
        self.invalidate();
    }

    /// Chooses something on the map or in its list.
    fn choose_on_map(&mut self, key: Key) {
        self.choose(Some(key));
        if self.face() == Face::Both {
            self.scroll_to_selected();
        }
    }

    // --- The mouse ----------------------------------------------------------------

    pub(super) fn map_click(&mut self, hit: Hit, ctrl: bool) {
        match hit {
            Hit::Player(i) => self.apply(Action::Player(i), ctrl),
            Hit::Layer(layer) => {
                self.map_layers.toggle(layer);
                self.layout_map();
                self.invalidate();
            }
            Hit::Distance(control) => {
                if let Some(scene) = &self.scene {
                    self.distances.pick(control, scene);
                }
                self.layout_map();
                self.invalidate();
            }
            Hit::ZoomIn => self.zoom_at_middle(MAP_ZOOM_STEP),
            Hit::ZoomOut => self.zoom_at_middle(1.0 / MAP_ZOOM_STEP),
            Hit::Fit => self.fit_map(),
            Hit::Thing(key) => {
                self.choose_on_map(key);
                // The map can still be dragged from a building.
                self.start_drag(Drag::Pan { last: self.mouse, moved: true });
            }
            Hit::Row(key) => {
                self.choose_on_map(key);
                self.look_at_chosen();
            }
            Hit::Canvas => self.start_drag(Drag::Pan { last: self.mouse, moved: false }),
            Hit::ToTimeline if self.face() == Face::Both => self.scroll_to_selected(),
            Hit::ToTimeline => self.set_face(Face::Timeline),
            Hit::Play => self.toggle_play(),
            Hit::Speed => {
                if let Some(d) = self.docs.get_mut(self.active) {
                    d.map_state.next_speed();
                }
                self.invalidate();
            }
            Hit::Track => {
                self.start_drag(Drag::Seek);
                self.seek_to_mouse();
            }
            Hit::Rest => {}
        }
    }

    /// The pointer moved with the map held.
    pub(super) fn pan(&mut self, last: (f32, f32), moved: bool) {
        let (dx, dy) = (self.mouse.0 - last.0, self.mouse.1 - last.1);
        if !moved && dx.hypot(dy) < DRAG_FROM {
            return;
        }
        self.drag = Some(Drag::Pan { last: self.mouse, moved: true });
        self.move_map(dx, dy);
    }

    fn move_map(&mut self, dx: f32, dy: f32) {
        if let (Some(scene), Some(d)) = (&self.scene, self.docs.get_mut(self.active)) {
            d.map_state.camera.drag(dx, dy, self.map_rects.canvas, &scene.terrain);
            self.invalidate();
        }
    }

    pub(super) fn seek_to_mouse(&mut self) {
        let Some(end) = self.scene.as_ref().map(|s| s.end) else { return };
        self.seek(self.map_rects.frame_at(self.mouse.0, end));
    }

    /// Goes to a moment.
    pub(crate) fn seek(&mut self, moment: f32) {
        let (Some(scene), Some(d)) = (&self.scene, self.docs.get_mut(self.active)) else { return };
        d.map_state.moment = moment.clamp(0.0, scene.end as f32);
        self.follow_moment();
        self.layout_map();
        self.invalidate();
    }

    pub(super) fn map_wheel(&mut self, notches: f32) {
        if contains(&self.map_rects.list, self.mouse.0, self.mouse.1) {
            if let Some(d) = self.docs.get_mut(self.active) {
                d.map_state.list_scroll -= notches * LIST_STEP;
            }
            self.layout_map();
        } else if self.map_rects.is_on_form(self.mouse.0, self.mouse.1) {
            self.distances.scroll(if notches > 0.0 { -1 } else { 1 }, self.map_rects.hidden_ways);
            self.layout_map();
        } else if contains(&self.map_rects.canvas, self.mouse.0, self.mouse.1) {
            self.zoom_map_by(MAP_ZOOM_STEP.powf(notches), self.mouse);
        } else if contains(&self.map_rects.track, self.mouse.0, self.mouse.1) {
            self.step(notches * STEP);
        }
        self.update_hover();
        self.invalidate();
    }

    fn step(&mut self, frames: f32) {
        let moment = self.doc().map_or(0.0, |d| d.map_state.moment);
        self.seek(moment + frames);
    }

    fn zoom_map_by(&mut self, factor: f32, at: (f32, f32)) {
        if let (Some(scene), Some(d)) = (&self.scene, self.docs.get_mut(self.active)) {
            d.map_state.camera.zoom_by(factor, at, self.map_rects.canvas, &scene.terrain);
            self.invalidate();
        }
    }

    fn zoom_at_middle(&mut self, factor: f32) {
        let c = self.map_rects.canvas;
        self.zoom_map_by(factor, (f32::midpoint(c.left, c.right), f32::midpoint(c.top, c.bottom)));
    }

    fn fit_map(&mut self) {
        if let Some(d) = self.docs.get_mut(self.active) {
            d.map_state.camera.fit();
        }
        self.invalidate();
    }

    // --- The keyboard and the playback ----------------------------------------------

    /// The zoom commands, when only the map is shown. Returns whether the action was one of them.
    pub(super) fn zoom_map(&mut self, action: Action) -> bool {
        match action {
            Action::ZoomIn => self.zoom_at_middle(MAP_ZOOM_STEP),
            Action::ZoomOut => self.zoom_at_middle(1.0 / MAP_ZOOM_STEP),
            Action::ZoomReset => self.fit_map(),
            _ => return false,
        }
        true
    }

    /// Keys of the map. Returns whether the key was used: with only the map shown, the keys of the timeline
    /// do nothing.
    pub(super) fn map_key(&mut self, key: VIRTUAL_KEY) -> bool {
        let face = self.face();
        match key {
            VK_M => {
                self.set_face(if face == Face::Map { Face::Timeline } else { Face::Map });
                return true;
            }
            VK_ESCAPE if self.doc().is_some_and(|d| d.selected.is_some() || d.map_state.hall.is_some()) => {
                self.choose(None);
                return true;
            }
            VK_SPACE if self.is_map_file() => {}
            VK_LEFT if self.is_map_file() => self.move_map(PAN_KEY, 0.0),
            VK_RIGHT if self.is_map_file() => self.move_map(-PAN_KEY, 0.0),
            VK_SPACE if face.has_map() => {
                self.toggle_play();
                return true;
            }
            _ if face != Face::Map => return false,
            VK_LEFT => self.step(-STEP),
            VK_RIGHT => self.step(STEP),
            VK_PRIOR => self.step(-PAGE),
            VK_NEXT => self.step(PAGE),
            VK_HOME => self.seek(0.0),
            VK_END => self.seek(f32::MAX),
            VK_UP => self.move_map(0.0, PAN_KEY),
            VK_DOWN => self.move_map(0.0, -PAN_KEY),
            // These have the same meaning on the map.
            VK_OEM_PLUS | VK_ADD | VK_OEM_MINUS | VK_SUBTRACT | VK_0 | VK_NUMPAD0 => return false,
            k if (VK_1.0..=VK_8.0).contains(&k.0) => return false,
            _ => {}
        }
        true
    }

    fn toggle_play(&mut self) {
        let Some(end) = self.scene.as_ref().map(|s| s.end) else { return };
        self.last_tick = Instant::now();
        if let Some(d) = self.docs.get_mut(self.active) {
            let state = &mut d.map_state;
            state.playing = !state.playing;
            // From the end it starts again.
            if state.playing && state.frame() >= end {
                state.moment = 0.0;
            }
        }
        self.invalidate();
    }

    /// Advances the playback. Returns whether it goes on.
    pub(super) fn play(&mut self, elapsed: Duration) -> bool {
        let (Some(scene), Some(d)) = (&self.scene, self.docs.get_mut(self.active)) else { return false };
        let state = &mut d.map_state;
        if !state.playing {
            return false;
        }
        let frames = elapsed.min(LONGEST_TICK).as_secs_f32() * 1000.0 / MS_PER_FRAME as f32;
        state.moment = (state.moment + frames * f32::from(state.speed())).min(scene.end as f32);
        state.playing = state.frame() < scene.end;
        let playing = state.playing;
        self.follow_moment();
        playing
    }
}
