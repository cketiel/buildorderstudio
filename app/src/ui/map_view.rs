//! The big map: the other half of a replay or a build order, with every building on the tile it was built on
//! and a time bar to go through the game.
//!
//! ```text
//! ┌ bar: map · players · what is shown ───────────┐
//! │ canvas                      │ building chosen │
//! │                       [+]   │ built so far    │
//! │                       [−]   │                 │
//! ├ time bar: play · clock · marks ───────────────┤
//! ```
//!
//! A map without a game can also go beside a column of another view: [`layout_beside`] places it.
//!
//! [`layout`] places everything for the moment shown, [`hit`] finds what is under the pointer and [`paint`]
//! draws it.
//!
//! | Module | Purpose |
//! | --- | --- |
//! | `camera` | What part of the map is seen, and how large |
//! | `distances` | The form of distances between bases, and the way over the map |
//! | `scene` | What is on the map, at every moment |
//! | `paint` | Drawing |

mod camera;
mod distances;
mod paint;
mod scene;

pub(crate) use camera::Camera;
pub(crate) use camera::Projection;
pub(crate) use distances::{Choice as DistanceChoice, Control as DistanceControl, Owner, Start};
pub(crate) use paint::{Shown, paint, paint_canvas, paint_form, paint_help};
pub(crate) use scene::{Building, Key, Leg, Scene, ScenePlayer, Step, Trip, Unit, size as building_size};

use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

use crate::platform::gfx::{Gfx, rect};
use crate::strings as s;

/// Heights of the bar over the map and of the time bar.
const BAR_H: f32 = 42.0;
const TIME_H: f32 = 56.0;
/// Width of the side panel, and of the narrowest view that has it.
const SIDE_W: f32 = 270.0;
const SIDE_FROM: f32 = 720.0;
/// Width of the narrowest map with the form of distances at its side.
const MIN_CANVAS: f32 = 320.0;
/// Height of the box of the building chosen, and of a row of the list.
const DETAILS_H: f32 = 176.0;
const ROW_H: f32 = 28.0;
/// Side of the zoom buttons.
const ZOOM_BUTTON: f32 = 32.0;
const PAD: f32 = 14.0;
/// How near its centre a unit is pointed at, in pixels of the map.
const UNIT_REACH: f32 = 20.0;
/// Radius of a scout, and how near its way is pointed at, in pixels of the window: right on it, it goes before the
/// buildings under it; a little further, after them.
const SCOUT_RADIUS: f32 = 12.0;
const ON_WAY: f32 = 3.0;
const NEAR_WAY: f32 = 8.0;

/// Which half of an open file is shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Face {
    /// The replay or the build order: its timeline.
    #[default]
    Timeline,
    Map,
    /// Both, side by side.
    Both,
}

impl Face {
    pub(crate) fn has_map(self) -> bool {
        self != Face::Timeline
    }

    pub(crate) fn has_timeline(self) -> bool {
        self != Face::Map
    }
}

/// What can be shown or hidden on the map.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Layer {
    Units,
    Scouting,
    Distances,
    Names,
    Grid,
}

impl Layer {
    /// In the order of the variants.
    const ALL: [Layer; 5] = [Layer::Units, Layer::Scouting, Layer::Distances, Layer::Names, Layer::Grid];

    /// Whether it shows something of a scene: a map without a game has only its places and its tiles.
    fn applies_to(self, scene: &Scene) -> bool {
        !scene.is_map_file || matches!(self, Layer::Distances | Layer::Grid)
    }

    fn label(self) -> &'static str {
        let t = s::tr();
        match self {
            Layer::Units => t.big_map_units,
            Layer::Scouting => t.big_map_scouting,
            Layer::Distances => t.big_map_distances,
            Layer::Names => t.big_map_names,
            Layer::Grid => t.big_map_grid,
        }
    }
}

/// The layers shown; the same for every file.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Layers([bool; Layer::ALL.len()]);

impl Default for Layers {
    fn default() -> Self {
        Self(Layer::ALL.map(|layer| matches!(layer, Layer::Units | Layer::Scouting)))
    }
}

impl Layers {
    /// Some layers and no other.
    pub(crate) fn only(shown: impl IntoIterator<Item = Layer>) -> Self {
        let mut layers = Self([false; Layer::ALL.len()]);
        for layer in shown {
            layers.0[layer as usize] = true;
        }
        layers
    }

    pub(crate) fn toggle(&mut self, layer: Layer) {
        let shown = &mut self.0[layer as usize];
        *shown = !*shown;
    }

    pub(crate) fn show(&mut self, layer: Layer) {
        self.0[layer as usize] = true;
    }

    pub(crate) fn hide(&mut self, layer: Layer) {
        self.0[layer as usize] = false;
    }

    fn is_on(self, layer: Layer) -> bool {
        self.0[layer as usize]
    }
}

/// Speeds of the playback, in times the game's Fastest.
const SPEEDS: [u16; 4] = [1, 4, 8, 16];

/// How the map of an open file is being looked at.
#[derive(Clone, Debug)]
pub(crate) struct MapState {
    pub face: Face,
    pub camera: Camera,
    /// The moment shown, in frames; between two while it plays.
    pub moment: f32,
    pub playing: bool,
    /// Index into [`SPEEDS`].
    speed: usize,
    /// Scroll offset of the list of buildings.
    pub list_scroll: f32,
    /// The player whose starting building is chosen: it is not in the timeline.
    pub hall: Option<usize>,
    /// Scroll offset of the timeline when the moment was last taken from it.
    pub taken_at: Option<f32>,
}

impl Default for MapState {
    fn default() -> Self {
        Self {
            face: Face::Timeline,
            camera: Camera::default(),
            moment: 0.0,
            playing: false,
            speed: 2,
            list_scroll: 0.0,
            hall: None,
            taken_at: None,
        }
    }
}

impl MapState {
    /// The frame shown.
    pub(crate) fn frame(&self) -> u32 {
        self.moment.max(0.0) as u32
    }

    pub(crate) fn next_speed(&mut self) {
        self.speed = (self.speed + 1) % SPEEDS.len();
    }

    /// Times the game's Fastest the playback goes at.
    pub(crate) fn speed(&self) -> u16 {
        SPEEDS[self.speed]
    }
}

/// A part of the map view.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Hit {
    Player(usize),
    Layer(Layer),
    /// A control of the form of distances.
    Distance(DistanceControl),
    ZoomIn,
    ZoomOut,
    /// The whole map.
    Fit,
    /// Something on the map.
    Thing(Key),
    /// A step of the list.
    Row(Key),
    /// The rest of the map.
    Canvas,
    /// Shows the building chosen in the timeline.
    ToTimeline,
    Play,
    Speed,
    Track,
    /// Anywhere else of the view.
    Rest,
}

impl Hit {
    /// Whether the pointer shows a hand over it.
    pub(crate) fn is_button(self) -> bool {
        !matches!(self, Hit::Canvas | Hit::Rest)
    }
}

/// Where everything goes.
#[derive(Default)]
pub(crate) struct Rects {
    pub area: D2D_RECT_F,
    title: D2D_RECT_F,
    pub canvas: D2D_RECT_F,
    side: Option<D2D_RECT_F>,
    /// The box of the building chosen; over the map without a side panel.
    details: Option<D2D_RECT_F>,
    /// The map goes beside a column of another view: it has no bar, and the form no frame.
    is_beside: bool,
    /// The form of distances, beside the map or over it.
    form: Option<D2D_RECT_F>,
    /// Its list of places, and how many do not fit.
    pub ways: D2D_RECT_F,
    pub hidden_ways: usize,
    list_title: D2D_RECT_F,
    pub list: D2D_RECT_F,
    /// The steps of the list, by their index in the scene, the last first.
    rows: Vec<usize>,
    /// The units on the map.
    troops: Vec<scene::Troop>,
    time: D2D_RECT_F,
    clock: D2D_RECT_F,
    pub track: D2D_RECT_F,
    /// Buttons, over everything else.
    buttons: Vec<(Hit, D2D_RECT_F)>,
}

/// What [`layout`] needs to know of the view.
pub(crate) struct Input<'a> {
    pub scene: &'a Scene,
    pub state: &'a MapState,
    /// The players shown.
    pub visible: [bool; 8],
    pub layers: Layers,
    pub distances: DistanceChoice,
    /// What is chosen.
    pub chosen: Option<Key>,
}

/// Places the parts of the view in `area` for the moment shown.
pub(crate) fn layout(g: &Gfx, area: D2D_RECT_F, inp: &Input<'_>) -> Rects {
    let t = s::tr();
    let mut r = Rects { area, ..Rects::default() };
    let f = &g.fonts;
    // Without room for the form, the map and the side panel, the form takes the place of the panel; without
    // room for the form and the map, it goes over it.
    let has_form = inp.layers.is_on(Layer::Distances);
    let width = area.right - area.left;
    let wide = !inp.scene.is_map_file && width >= SIDE_FROM && !(has_form && width < SIDE_W + distances::ROOM + MIN_CANVAS);
    let bar_bottom = area.top + BAR_H;
    let time_top = if inp.scene.is_map_file { area.bottom } else { area.bottom - TIME_H };

    // The bar, from the right: what is shown, then the players.
    let mut x = area.right - 10.0;
    let (top, bottom) = (area.top + 7.0, bar_bottom - 7.0);
    for layer in Layer::ALL.into_iter().rev().filter(|layer| layer.applies_to(inp.scene)) {
        let w = g.measure(layer.label(), &f.small) + 22.0;
        if x - w < area.left + 10.0 {
            break;
        }
        r.buttons.push((Hit::Layer(layer), rect(x - w, top, x, bottom)));
        x -= w + 6.0;
    }
    x -= 8.0;
    for (i, player) in inp.scene.players.iter().enumerate().rev() {
        let w = (g.measure(&player.name, &f.small) + 38.0).min(150.0);
        if x - w < area.left + 40.0 {
            break;
        }
        r.buttons.push((Hit::Player(i), rect(x - w, top, x, bottom)));
        x -= w + 6.0;
    }
    r.title = rect(area.left + PAD, area.top, x - 6.0, bar_bottom);

    let side_left = if wide { area.right - SIDE_W } else { area.right };
    r.canvas = rect(area.left, bar_bottom, side_left, time_top);
    if has_form {
        let (left, top) = (r.canvas.left + distances::MARGIN, r.canvas.top + distances::MARGIN);
        let room = rect(left, top, left + distances::WIDTH, r.canvas.bottom - distances::MARGIN);
        let form = distances::layout(g, room, inp.scene, &inp.distances);
        (r.form, r.ways, r.hidden_ways) = (Some(form.area), form.list, form.hidden);
        if side_left - area.left >= distances::ROOM + MIN_CANVAS {
            r.canvas.left += distances::ROOM;
        }
        r.buttons.extend(form.controls);
    }
    r.place_canvas_buttons(&[Hit::ZoomIn, Hit::ZoomOut, Hit::Fit]);

    let details = if wide {
        r.side = Some(rect(side_left, bar_bottom, area.right, time_top));
        Some(rect(side_left + PAD, bar_bottom + 12.0, area.right - PAD, bar_bottom + 12.0 + DETAILS_H))
    } else {
        // Under the form, or over the map; only when there is something to tell.
        let card = if let Some(form) = r.form.filter(|f| f.right <= r.canvas.left && f.bottom + DETAILS_H + 24.0 <= time_top) {
            rect(form.left, form.bottom + 12.0, form.right, form.bottom + 12.0 + DETAILS_H)
        } else {
            let left = r.canvas.left + 12.0;
            rect(left, time_top - DETAILS_H - 12.0, left + SIDE_W - 2.0 * PAD, time_top - 12.0)
        };
        inp.chosen.map(|_| card)
    };
    r.details = details;
    if let (Some(b), Some(chosen)) = (details, inp.chosen)
        && chosen.event.is_some()
    {
        let w = g.measure(t.big_map_to_timeline, &f.small) + 8.0;
        r.buttons.push((Hit::ToTimeline, rect(b.left + 6.0, b.bottom - 26.0, b.left + 6.0 + w, b.bottom - 6.0)));
    }
    if let Some(side) = r.side {
        let y = bar_bottom + DETAILS_H + 26.0;
        r.list_title = rect(side.left + PAD, y, side.right - PAD, y + 20.0);
        r.list = rect(side.left + 1.0, y + 26.0, side.right, side.bottom);
        r.rows = inp.scene.started(inp.state.frame(), inp.visible);
    }
    if inp.layers.is_on(Layer::Units) {
        r.troops = inp.scene.troops(inp.state.frame(), inp.visible);
    }

    if inp.scene.is_map_file {
        return r;
    }
    r.time = rect(area.left, time_top, area.right, area.bottom);
    let mid = f32::midpoint(time_top, area.bottom);
    r.buttons.push((Hit::Play, rect(area.left + PAD, mid - 16.0, area.left + PAD + 32.0, mid + 16.0)));
    r.clock = rect(area.left + 56.0, mid - 14.0, area.left + 112.0, mid + 14.0);
    let speed = rect(area.right - PAD - 40.0, mid - 13.0, area.right - PAD, mid + 13.0);
    r.buttons.push((Hit::Speed, speed));
    r.track = rect(area.left + 122.0, time_top + 8.0, speed.left - 18.0, area.bottom - 8.0);
    r
}

/// Places a map without a game in `canvas` and, when its distances are shown, the form in the width of `column` from its
/// top on, as tall as it needs.
pub(crate) fn layout_beside(g: &Gfx, area: D2D_RECT_F, canvas: D2D_RECT_F, column: D2D_RECT_F, inp: &Input<'_>) -> Rects {
    let mut r = Rects { area, canvas, is_beside: true, ..Rects::default() };
    if inp.layers.is_on(Layer::Distances) {
        let room = rect(column.left, column.top, column.right, f32::INFINITY);
        let form = distances::layout(g, room, inp.scene, &inp.distances);
        (r.form, r.ways) = (Some(form.area), form.list);
        r.buttons = form.controls;
    }
    r.place_canvas_buttons(&[Hit::ZoomIn, Hit::ZoomOut, Hit::Fit, Hit::Layer(Layer::Grid)]);
    r
}

impl Rects {
    /// Places buttons over the map, down its right side.
    fn place_canvas_buttons(&mut self, hits: &[Hit]) {
        let right = self.canvas.right - 12.0;
        for (i, &hit) in hits.iter().enumerate() {
            let y = self.canvas.top + 12.0 + i as f32 * (ZOOM_BUTTON + 4.0);
            self.buttons.push((hit, rect(right - ZOOM_BUTTON, y, right, y + ZOOM_BUTTON)));
        }
    }

    /// Where the form of distances ends.
    pub(crate) fn form_bottom(&self) -> Option<f32> {
        self.form.map(|form| form.bottom)
    }

    /// The largest scroll offset of the list.
    pub(crate) fn max_list_scroll(&self) -> f32 {
        (self.rows.len() as f32 * ROW_H + 8.0 - (self.list.bottom - self.list.top)).max(0.0)
    }

    /// Whether a point is on the form of distances.
    pub(crate) fn is_on_form(&self, x: f32, y: f32) -> bool {
        self.form.is_some_and(|b| contains(&b, x, y))
    }

    /// The frame the pointer is at on the time bar.
    pub(crate) fn frame_at(&self, x: f32, end: u32) -> f32 {
        let width = (self.track.right - self.track.left).max(1.0);
        ((x - self.track.left) / width).clamp(0.0, 1.0) * end as f32
    }
}

fn contains(r: &D2D_RECT_F, x: f32, y: f32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

/// What is under a point of the window; `None` outside the view.
pub(crate) fn hit(g: &Gfx, r: &Rects, inp: &Input<'_>, x: f32, y: f32) -> Option<Hit> {
    if !contains(&r.area, x, y) {
        return None;
    }
    if let Some(&(hit, _)) = r.buttons.iter().find(|(_, b)| contains(b, x, y)) {
        return Some(hit);
    }
    if r.is_on_form(x, y) {
        return Some(Hit::Rest);
    }
    if inp.chosen.is_some() && r.details.is_some_and(|b| contains(&b, x, y)) {
        return Some(Hit::Rest);
    }
    if contains(&r.list, x, y) {
        let row = ((y - r.list.top + inp.state.list_scroll) / ROW_H) as usize;
        return Some(r.rows.get(row).map_or(Hit::Rest, |&i| Hit::Row(inp.scene.steps[i].key())));
    }
    if contains(&r.track, x, y) {
        return Some(Hit::Track);
    }
    if contains(&r.canvas, x, y) {
        let view = inp.state.camera.projection(r.canvas, &inp.scene.terrain);
        // A map without a game is there for its distances: its places are chosen on it.
        if inp.scene.is_map_file && inp.layers.is_on(Layer::Distances) {
            let place = distances::place_at(g, &inp.scene.starts, view, r.canvas, x, y);
            return Some(place.map_or(Hit::Canvas, |place| Hit::Distance(DistanceControl::To(place))));
        }
        let at = view.to_map(x, y);
        let frame = inp.state.frame();
        let shows_scouts = inp.layers.is_on(Layer::Scouting);
        let on_way = |reach: f32| {
            let reach = reach * replay::position::TILE_SIZE as f32 / view.tile();
            inp.scene.scout_near(at, reach, frame, inp.visible, inp.chosen).filter(|_| shows_scouts)
        };
        let is_scout = |t: &&Trip| {
            let place = Scene::scout_place(t, frame, inp.chosen);
            place.is_some_and(|p| (view.x(p.x) - x).hypot(view.y(p.y) - y) <= SCOUT_RADIUS)
        };
        let scout = inp.scene.scouts(frame, inp.visible).find(is_scout).map(Trip::key).filter(|_| shows_scouts);
        let near = |t: &&scene::Troop| (t.at.x - at.x).hypot(t.at.y - at.y) <= UNIT_REACH;
        let unit = r.troops.iter().rfind(near).map(|t| t.key);
        let thing = scout
            .or(unit)
            .or_else(|| on_way(ON_WAY))
            .or_else(|| inp.scene.building_at(at, frame, inp.visible))
            .or_else(|| on_way(NEAR_WAY));
        return Some(thing.map_or(Hit::Canvas, Hit::Thing));
    }
    Some(Hit::Rest)
}

/// Short help shown next to the pointer.
fn tooltip(hit: Hit, playing: bool, is_beside: bool) -> Option<&'static str> {
    let t = s::tr();
    Some(match hit {
        Hit::ZoomIn => t.big_map_zoom_in,
        Hit::ZoomOut => t.big_map_zoom_out,
        Hit::Fit => t.big_map_fit,
        Hit::Play if playing => t.big_map_pause,
        Hit::Play => t.big_map_play,
        Hit::Speed => t.big_map_speed,
        // Beside a column its button has only a picture; in the bar, its name.
        Hit::Layer(Layer::Grid) if is_beside => t.big_map_grid,
        Hit::Distance(control) => return distances::tooltip(control),
        _ => return None,
    })
}
