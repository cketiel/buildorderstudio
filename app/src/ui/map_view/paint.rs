//! Drawing the map view.

use maps::MapId;
use maps::Terrain;
use replay::build_order::Item;
use replay::header::Race;
use replay::ids::UnitType;
use replay::position::{Position, TILE_SIZE};
use sc_data::tileset::TILE_PIXELS;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

use super::camera::MapPoint;
use super::distances;
use super::scene::{Building, Key, Step, Troop, size};
use super::{DistanceChoice, Hit, Layer, Layers, MapState, PAD, Projection, ROW_H, Rects, Scene, Trip};
use crate::i18n::fill;
use crate::platform::gfx::{Gfx, Painter, Picture, PictureKey, rect, rgba};
use crate::services::game_art::{GROUND_LEVELS, GameArt, tinted};
use crate::strings as s;
use crate::ui::shell::paint_wrapped_in;
use crate::ui::theme::{
    ACCENT, BG, BORDER, CARD, CARD_HOVER, FAINT, MAP_GAS, MAP_MINERALS, MAP_VOID, MUTED, PANEL, SHADOW, SUCCESS, TEXT, TOOLTIP, WHITE,
};
use crate::ui::view::{centered, clock, item_image, lighter};

/// Tiles on a side of the squares the ground is drawn in.
const SQUARE: usize = 16;
/// Radius of a start location.
const START_RADIUS: f32 = 7.0;
/// Opacity of a building not finished, and of the way a scout has still to go.
const UNFINISHED: f32 = 0.5;
const TO_GO: f32 = 0.35;
/// Side of the worker drawn at the head of a way, and room for the label over its end.
const SCOUT_ICON: f32 = 22.0;
const LABEL_STEP: f32 = 24.0;
/// Side of a unit on the map, in its pixels, and the least it is drawn at, in the window's.
const UNIT_SIDE: f32 = 40.0;
const MIN_UNIT: f32 = 16.0;
/// The smallest tile whose grid is drawn whole; under it, a line every so many tiles.
const GRID_FROM: f32 = 7.0;
const FAR_GRID: usize = 8;

const ICON_PLAY: &str = "\u{E768}";
const ICON_PAUSE: &str = "\u{E769}";
const ICON_ZOOM_IN: &str = "\u{E710}";
const ICON_ZOOM_OUT: &str = "\u{E738}";
const ICON_FIT: &str = "\u{E740}";
const ICON_GRID: &str = "\u{E80A}";

/// Everything [`paint`] needs for one frame.
pub(crate) struct Shown<'a> {
    pub scene: &'a Scene,
    pub state: &'a MapState,
    pub rects: &'a Rects,
    pub layers: Layers,
    pub distances: DistanceChoice,
    pub visible: [bool; 8],
    /// What is chosen.
    pub chosen: Option<Key>,
    pub hover: Option<Hit>,
    pub mouse: (f32, f32),
    pub art: &'a GameArt,
}

impl Shown<'_> {
    /// Whether the pointer is on something, on the map or in the list.
    fn is_pointed(&self, key: Key) -> bool {
        self.hover == Some(Hit::Thing(key)) || self.hover == Some(Hit::Row(key))
    }
}

/// Draws the map view.
pub(crate) fn paint(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>) {
    let r = v.rects;
    p.clip(r.area);
    p.fill(rect(r.area.left, r.canvas.top, r.canvas.right, r.canvas.bottom), rgba(MAP_VOID, 1.0));
    p.clip(r.canvas);
    paint_map(p, g, v);
    p.unclip();
    if let Some(form) = r.form {
        distances::paint(p, g, v, form);
    }
    paint_bar(p, g, v);
    if let Some(side) = r.side {
        p.fill(side, rgba(PANEL, 1.0));
        p.fill(rect(side.left, side.top, side.left + 1.0, side.bottom), rgba(BORDER, 1.0));
        paint_list(p, g, v);
    }
    if let Some(b) = r.details {
        paint_details(p, g, v, b);
    }
    if !v.scene.is_map_file {
        paint_time(p, g, v);
    }
    paint_help(p, g, v);
    p.unclip();
}

/// Draws only the map, in its place, with its buttons.
pub(crate) fn paint_canvas(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>) {
    p.fill(v.rects.canvas, rgba(MAP_VOID, 1.0));
    p.clip(v.rects.canvas);
    paint_map(p, g, v);
    p.unclip();
}

/// Draws only the form of distances, if it is shown.
pub(crate) fn paint_form(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>) {
    if let Some(form) = v.rects.form {
        distances::paint(p, g, v, form);
    }
}

/// The short help next to the pointer.
pub(crate) fn paint_help(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>) {
    let r = v.rects;
    if let Some(text) = v.hover.and_then(|h| super::tooltip(h, v.state.playing, r.is_beside)) {
        let w = g.measure(text, &g.fonts.small) + 16.0;
        let x = (v.mouse.0 + 12.0).min(r.area.right - w - 6.0);
        let y = if v.mouse.1 + 44.0 > r.area.bottom { v.mouse.1 - 30.0 } else { v.mouse.1 + 20.0 };
        let b = rect(x, y, x + w, y + 22.0);
        p.fill_round(b, 5.0, rgba(TOOLTIP, 1.0));
        p.stroke_round(inset(b), 5.0, rgba(BORDER, 1.0), 1.0);
        p.text(text, &g.fonts.small_center, b, rgba(TEXT, 1.0));
    }
}

pub(super) fn inset(b: D2D_RECT_F) -> D2D_RECT_F {
    rect(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5)
}

pub(super) fn overlaps(a: &D2D_RECT_F, b: &D2D_RECT_F) -> bool {
    a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top
}

/// How many times pictures of 64 pixels a tile are halved to be drawn at `tile` physical pixels: the smallest
/// that is not enlarged.
fn level_for(tile: f32) -> usize {
    (0..GROUND_LEVELS).take_while(|&level| (TILE_PIXELS >> (level + 1)) as f32 >= tile).count()
}

/// The map itself, its buildings and the ways of the scouts.
fn paint_map(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>) {
    let (scene, canvas) = (v.scene, v.rects.canvas);
    let view = v.state.camera.projection(canvas, &scene.terrain);
    let frame = v.state.frame();
    paint_ground(p, v.art, &scene.terrain, canvas, view);
    let shown: Vec<usize> = (0..scene.buildings.len()).filter(|&i| scene.is_shown(i, frame, v.visible)).collect();

    for neutral in scene.terrain.neutrals() {
        // Under a building for its gas, the geyser is not seen.
        let point = MapPoint { x: neutral.position.x as f32, y: neutral.position.y as f32 };
        let taken = shown.iter().any(|&i| scene.buildings[i].site.done <= frame && scene.buildings[i].footprint().center() == point);
        if !taken {
            paint_neutral(p, v.art, neutral.kind, point, canvas, view);
        }
    }
    if v.layers.is_on(Layer::Grid) {
        paint_grid(p, v, view);
    }
    for &start in scene.terrain.starts() {
        p.ring(view.x(start.x as f32), view.y(start.y as f32), START_RADIUS, rgba(WHITE, 0.75), 1.5);
    }
    for (i, player) in scene.players.iter().enumerate() {
        if let (Some(start), true) = (player.start, v.visible.get(i).copied().unwrap_or(true)) {
            p.ring(view.x(start.x as f32), view.y(start.y as f32), START_RADIUS, rgba(lighter(player.color), 1.0), 2.5);
        }
    }
    for &i in &shown {
        paint_building(p, v, i, view);
    }
    for troop in &v.rects.troops {
        paint_troop(p, g, v, troop, view);
    }
    if v.layers.is_on(Layer::Scouting) {
        paint_trips(p, g, v, view);
    }
    if v.layers.is_on(Layer::Distances) {
        distances::paint_ways(p, g, v, view);
    } else if v.rects.is_beside {
        distances::paint_mains(p, g, &scene.starts, view);
    }
    for &i in &shown {
        let key = scene.buildings[i].key();
        if v.layers.is_on(Layer::Names) || v.is_pointed(key) || v.chosen == Some(key) {
            paint_name(p, g, &scene.buildings[i], view);
        }
    }
    paint_numbers(p, g, v, &shown, view);
    let t = s::tr();
    let notice = if scene.terrain.pixels().is_empty() {
        Some(t.plan_no_ground.to_owned())
    } else if let Some(replay) = &scene.missing_replay {
        Some(fill(t.big_map_no_replay, &[replay]))
    } else if v.art.is_without_game() {
        Some(t.big_map_no_game.to_owned())
    } else {
        None
    };
    // The form of distances is in its place, and says what it lacks.
    if let Some(text) = notice.as_deref().filter(|_| v.rects.form.is_none()) {
        let whole = g.measure(text, &g.fonts.small) + 24.0;
        let w = whole.min(canvas.right - canvas.left - 80.0).max(80.0);
        // Lines break between words, so they never fill the whole width.
        let lines = if whole <= w { 1.0 } else { (whole / w * 1.1).ceil() };
        let b = rect(canvas.left + 12.0, canvas.top + 12.0, canvas.left + 12.0 + w, canvas.top + 20.0 + lines * 16.0);
        p.fill_round(b, 5.0, rgba(BG, 0.85));
        paint_wrapped_in(p, g, text, rect(b.left + 10.0, b.top + 4.0, b.right - 6.0, b.bottom), &g.fonts.small, MUTED);
    }
    let grid = Hit::Layer(Layer::Grid);
    for (hit, icon) in [(Hit::ZoomIn, ICON_ZOOM_IN), (Hit::ZoomOut, ICON_ZOOM_OUT), (Hit::Fit, ICON_FIT), (grid, ICON_GRID)] {
        // Without a column at its side, the grid is in the bar.
        if hit == grid && !v.rects.is_beside {
            continue;
        }
        if let Some(&(_, b)) = v.rects.buttons.iter().find(|(h, _)| *h == hit) {
            let on = v.hover == Some(hit);
            p.fill_round(b, 6.0, rgba(if on { CARD_HOVER } else { PANEL }, 0.95));
            let is_pressed = hit == grid && v.layers.is_on(Layer::Grid);
            p.stroke_round(inset(b), 6.0, rgba(if is_pressed { ACCENT } else { BORDER }, 1.0), 1.0);
            p.text(icon, &g.fonts.icons, b, rgba(if on { TEXT } else { MUTED }, 1.0));
        }
    }
}

/// The ground: the game's own when it is here, the average colour of each tile until then.
fn paint_ground(p: &Painter<'_>, art: &GameArt, terrain: &Terrain, canvas: D2D_RECT_F, view: Projection) {
    let side = TILE_SIZE as f32;
    let whole = view.rect(0.0, 0.0, f32::from(terrain.width()) * side, f32::from(terrain.height()) * side);
    let Some(ground) = art.ground(terrain.id()) else {
        if terrain.pixels().is_empty() {
            p.fill(whole, rgba(CARD, 1.0));
        } else {
            p.terrain(terrain, whole);
        }
        return;
    };
    let map: MapId = terrain.id();
    let scale = p.scale();
    let level = level_for(view.tile() * scale);
    // On whole pixels of the screen, so that no line is seen between two squares.
    let snap = |x: f32| (x * scale).round() / scale;
    let square = SQUARE as f32 * side;
    let pixels = (SQUARE * (TILE_PIXELS >> level)) as u32;
    p.clip(whole);
    for row in 0..usize::from(terrain.height()).div_ceil(SQUARE) {
        for column in 0..usize::from(terrain.width()).div_ceil(SQUARE) {
            let (left, top) = (column as f32 * square, row as f32 * square);
            let b = rect(snap(view.x(left)), snap(view.y(top)), snap(view.x(left + square)), snap(view.y(top + square)));
            if overlaps(&b, &canvas) {
                p.picture(PictureKey::Ground { map, column, row, level }, b, 1.0, || Picture {
                    pixels: ground.picture(terrain, (column * SQUARE, row * SQUARE), SQUARE, level),
                    width: pixels,
                    height: pixels,
                });
            }
        }
    }
    p.unclip();
}

/// A resource or a building of the map itself, with its centre at a point.
fn paint_neutral(p: &Painter<'_>, art: &GameArt, kind: UnitType, at: MapPoint, canvas: D2D_RECT_F, view: Projection) {
    let (width, height) = size(kind);
    let (width, height) = (f32::from(width), f32::from(height));
    let ground = view.rect(at.x - width / 2.0, at.y - height / 2.0, width, height);
    if overlaps(&ground, &canvas) && !sprite(p, art, kind, at, 0, view, 1.0) {
        p.fill(ground, rgba(if kind == maps::GEYSER { MAP_GAS } else { MAP_MINERALS }, 0.9));
    }
}

/// Draws a sprite of the game with its unit's centre at a point of the map; `false` when it is not here.
fn sprite(p: &Painter<'_>, art: &GameArt, kind: UnitType, at: MapPoint, color: u32, view: Projection, opacity: f32) -> bool {
    let Some(picture) = art.sprite(kind) else { return false };
    let level = level_for(view.tile() * p.scale());
    // Pixels of the window for one of the sprite.
    let ratio = view.tile() / TILE_PIXELS as f32;
    let (left, top) = (view.x(at.x) + picture.left * ratio, view.y(at.y) + picture.top * ratio);
    let b = rect(left, top, left + picture.width as f32 * ratio, top + picture.height as f32 * ratio);
    p.picture(PictureKey::Sprite { kind, color, level }, b, opacity, || {
        let made = tinted(picture, color, level);
        Picture { pixels: made.pixels, width: made.width as u32, height: made.height as u32 }
    });
    true
}

fn paint_grid(p: &Painter<'_>, v: &Shown<'_>, view: Projection) {
    let (terrain, canvas) = (&v.scene.terrain, v.rects.canvas);
    let side = TILE_SIZE as f32;
    let (right, bottom) = (view.x(f32::from(terrain.width()) * side), view.y(f32::from(terrain.height()) * side));
    let color = rgba(WHITE, 0.13);
    let step = if view.tile() >= GRID_FROM { 1 } else { FAR_GRID };
    for i in (0..=terrain.width()).step_by(step) {
        let x = view.x(f32::from(i) * side);
        if x >= canvas.left && x <= canvas.right {
            p.line(x, view.top.max(canvas.top), x, bottom.min(canvas.bottom), color, 1.0);
        }
    }
    for i in (0..=terrain.height()).step_by(step) {
        let y = view.y(f32::from(i) * side);
        if y >= canvas.top && y <= canvas.bottom {
            p.line(view.left.max(canvas.left), y, right.min(canvas.right), y, color, 1.0);
        }
    }
}

/// A rectangle of dashes.
fn dashed_rect(p: &Painter<'_>, b: D2D_RECT_F, color: u32, width: f32) {
    let c = rgba(color, 1.0);
    p.dashed(b.left, b.top, b.right, b.top, c, width);
    p.dashed(b.right, b.top, b.right, b.bottom, c, width);
    p.dashed(b.right, b.bottom, b.left, b.bottom, c, width);
    p.dashed(b.left, b.bottom, b.left, b.top, c, width);
}

/// A building on its tiles: whole when it is finished, translucent with its progress until then.
fn paint_building(p: &Painter<'_>, v: &Shown<'_>, index: usize, view: Projection) {
    let building = &v.scene.buildings[index];
    let frame = v.state.frame();
    let color = v.scene.players[building.player].color;
    let area = building.footprint();
    let b = view.rect(area.left, area.top, area.width, area.height);
    // The sprite goes past the tiles a little.
    let around = rect(b.left - 40.0, b.top - 40.0, b.right + 40.0, b.bottom + 40.0);
    if !overlaps(&around, &v.rects.canvas) {
        return;
    }
    let done = frame >= building.site.done;
    let edge = lighter(color);
    p.fill(b, rgba(color, if done { 0.22 } else { 0.30 }));
    let opacity = if done { 1.0 } else { UNFINISHED };
    if !sprite(p, v.art, building.site.building, area.center(), color, view, opacity) {
        p.fill(b, rgba(color, 0.5 * opacity));
        let side = (b.right - b.left).min(b.bottom - b.top);
        let (x, y) = (f32::midpoint(b.left, b.right), f32::midpoint(b.top, b.bottom));
        let icon = rect(x - side / 2.0, y - side / 2.0, x + side / 2.0, y + side / 2.0);
        item_image(p, Item::Building(building.site.building), icon, color, opacity);
    }
    let pointed = v.is_pointed(building.key());
    if v.chosen == Some(building.key()) {
        p.stroke_round(b, 0.0, rgba(SHADOW, 0.8), 4.5);
        p.stroke_round(b, 0.0, rgba(WHITE, 1.0), 2.5);
    } else if !done || building.approximate {
        dashed_rect(p, b, if pointed { WHITE } else { edge }, 1.3);
    } else {
        p.stroke_round(b, 0.0, rgba(if pointed { WHITE } else { edge }, if pointed { 1.0 } else { 0.8 }), 1.2);
    }
    if !done {
        let total = building.site.done.saturating_sub(building.site.from).max(1) as f32;
        let part = frame.saturating_sub(building.site.from) as f32 / total;
        let bar = rect(b.left, b.bottom + 2.0, b.right, b.bottom + 6.0);
        p.fill(bar, rgba(SHADOW, 0.7));
        p.fill(rect(bar.left, bar.top, bar.left + (bar.right - bar.left) * part, bar.bottom), rgba(SUCCESS, 1.0));
    }
}

/// Units where they went when they were made: one, or all those of a kind with how many they are.
fn paint_troop(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>, troop: &Troop, view: Projection) {
    let color = v.scene.players[troop.key.player].color;
    let (x, y) = (view.x(troop.at.x), view.y(troop.at.y));
    let half = (UNIT_SIDE / TILE_SIZE as f32 * view.tile() / 2.0).max(MIN_UNIT / 2.0);
    let b = rect(x - half, y - half, x + half, y + half);
    if !overlaps(&b, &v.rects.canvas) {
        return;
    }
    let pointed = v.is_pointed(troop.key);
    if v.chosen == Some(troop.key) || pointed {
        p.ring(x, y, half * 0.9, rgba(WHITE, if pointed { 0.8 } else { 1.0 }), 2.0);
    }
    p.circle(x, y + half * 0.15, half * 0.75, rgba(lighter(color), 0.22));
    // From afar the sprite is a few pixels: its icon is larger.
    if half <= MIN_UNIT / 2.0 || !sprite(p, v.art, troop.kind, troop.at, color, view, 1.0) {
        item_image(p, Item::Unit(troop.kind), b, color, 1.0);
    }
    if troop.count > 1 {
        let text = format!("×{}", troop.count);
        let w = g.measure(&text, &g.fonts.badge) + 6.0;
        let label = rect(x + half * 0.4, y + half * 0.4, x + half * 0.4 + w, y + half * 0.4 + 13.0);
        p.fill_round(label, 3.0, rgba(BG, 0.85));
        centered(p, g, &text, &g.fonts.badge, label, rgba(TEXT, 1.0));
    }
}

/// The top left corner of something drawn, on the screen.
struct Corner {
    x: f32,
    y: f32,
}

/// The number of each step beside what it made, the first steps before the rest: one that does not fit is left
/// out until the map is seen from nearer.
fn paint_numbers(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>, shown: &[usize], view: Projection) {
    let buildings = shown.iter().map(|&i| &v.scene.buildings[i]).map(|b| {
        let area = b.footprint();
        (b.key(), Corner { x: view.x(area.left), y: view.y(area.top) })
    });
    let units = v.rects.troops.iter().filter(|t| t.count == 1).map(|t| {
        let half = (UNIT_SIDE / 2.0 * view.tile() / TILE_SIZE as f32).max(MIN_UNIT / 2.0);
        (t.key, Corner { x: view.x(t.at.x) - half, y: view.y(t.at.y) - half })
    });
    let scouts = v.scene.scouts(v.state.frame(), v.visible).filter(|_| v.layers.is_on(Layer::Scouting)).filter_map(|trip| {
        let place = Scene::scout_place(trip, v.state.frame(), v.chosen)?;
        Some((trip.key(), Corner { x: view.x(place.x) - SCOUT_ICON / 2.0 - 4.0, y: view.y(place.y) - SCOUT_ICON / 2.0 - 2.0 }))
    });
    let mut labels: Vec<(&Step, Corner)> = scouts
        .chain(buildings)
        .chain(units)
        .filter_map(|(key, corner)| Some((v.scene.step_of(key).filter(|s| s.number > 0)?, corner)))
        .collect();
    // A scout goes over whatever it passes: its number is never the one left out.
    let is_first = |step: &Step| v.chosen == Some(step.key()) || v.is_pointed(step.key()) || step.item == Item::Scout;
    labels.sort_by_key(|(step, _)| (!is_first(step), step.number));
    let mut taken: Vec<D2D_RECT_F> = Vec::new();
    for (step, Corner { x, y }) in labels {
        let text = step.number.to_string();
        let w = g.measure(&text, &g.fonts.badge) + 7.0;
        let b = rect(x - 3.0, y - 5.0, x - 3.0 + w, y + 8.0);
        if !overlaps(&b, &v.rects.canvas) || taken.iter().any(|t| overlaps(t, &b)) {
            continue;
        }
        p.fill_round(b, 4.0, rgba(BG, 0.9));
        p.stroke_round(inset(b), 4.0, rgba(lighter(v.scene.players[step.player].color), 1.0), 1.0);
        centered(p, g, &text, &g.fonts.badge, b, rgba(TEXT, 1.0));
        taken.push(b);
    }
}

/// The name of a building over it, readable on any ground.
fn paint_name(p: &Painter<'_>, g: &Gfx, building: &Building, view: Projection) {
    let area = building.footprint();
    let (x, y) = (view.x(area.left + area.width / 2.0), view.y(area.top) - 18.0);
    let text = match building.site.event {
        Some(_) => format!("{} {}", building.name(), clock(building.site.from)),
        None => building.name().to_owned(),
    };
    let half = g.measure(&text, &g.fonts.small) / 2.0 + 5.0;
    let b = rect(x - half, y, x + half, y + 16.0);
    p.fill_round(b, 3.0, rgba(BG, 0.78));
    p.text(&text, &g.fonts.small_center, b, rgba(TEXT, 1.0));
}

/// The ways of the scouts: what is left to go is faint, and the worker goes at the head. Once there it is seen,
/// at the end of its way, while it is chosen.
fn paint_trips(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>, view: Projection) {
    let frame = v.state.frame();
    // The chosen one over the rest.
    let mut trips: Vec<&Trip> = v.scene.scouts(frame, v.visible).collect();
    trips.sort_by_key(|t| (v.chosen == Some(t.key()), v.is_pointed(t.key())));
    let place = |point: Position| (view.x(point.x as f32), view.y(point.y as f32));
    for trip in &trips {
        let color = lighter(v.scene.players[trip.player].color);
        let (chosen, pointed) = (v.chosen == Some(trip.key()), v.is_pointed(trip.key()));
        let whole: Vec<(f32, f32)> = trip.legs.iter().flat_map(|leg| leg.points.iter().copied().map(place)).collect();
        let faint = if chosen || pointed { TO_GO * 2.0 } else { TO_GO };
        polyline(p, &whole, color, faint, if pointed { 3.0 } else { 1.6 });
        if frame < trip.arrival() || chosen {
            let gone: Vec<(f32, f32)> = trip.travelled(frame).iter().map(|p| (view.x(p.x), view.y(p.y))).collect();
            polyline(p, &gone, SHADOW, 0.6, if chosen { 6.5 } else { 5.0 });
            polyline(p, &gone, color, 1.0, if chosen { 3.4 } else { 2.4 });
        }
    }
    let mut labels: Vec<D2D_RECT_F> = Vec::new();
    for trip in trips.iter().rev() {
        let Some((x, y)) = trip.end().map(place) else { continue };
        let length: f32 = trip.legs.iter().map(super::Leg::length).sum();
        let tiles = s::decimal(f64::from(length) / f64::from(TILE_SIZE), 0);
        let times = fill(s::tr().big_map_scout_trip, &[&s::moment(trip.left), &s::moment(trip.arrival()), &tiles]);
        let number = v.scene.step_of(trip.key()).map_or(0, |step| step.number);
        let text = format!("{number}. {times}");
        // Scouts that end at the same base have their labels one over the other.
        let at = (1..=trips.len()).map(|k| (x, y - LABEL_STEP * k as f32));
        let free = |at: &(f32, f32)| !labels.iter().any(|l| overlaps(l, &distances::label_place(g, v.rects.canvas, &text, *at)));
        let at = at.clone().find(free).unwrap_or((x, y + LABEL_STEP));
        labels.push(distances::label(p, g, v.rects.canvas, &text, at));
    }
    for trip in &trips {
        let Some(point) = Scene::scout_place(trip, frame, v.chosen) else { continue };
        let (x, y, half) = (view.x(point.x), view.y(point.y), SCOUT_ICON / 2.0);
        let player = v.scene.players[trip.player].color;
        let ring = if v.chosen == Some(trip.key()) || v.is_pointed(trip.key()) { WHITE } else { lighter(player) };
        p.circle(x, y, half + 1.0, rgba(BG, 0.8));
        p.ring(x, y, half + 1.0, rgba(ring, 1.0), 1.5);
        item_image(p, Item::Unit(trip.worker), rect(x - half, y - half, x + half, y + half), player, 1.0);
    }
}

/// Lines from point to point.
fn polyline(p: &Painter<'_>, points: &[(f32, f32)], color: u32, opacity: f32, width: f32) {
    for w in points.windows(2) {
        p.line(w[0].0, w[0].1, w[1].0, w[1].1, rgba(color, opacity), width);
    }
}

/// The bar over the map: its name, the players and what is shown.
fn paint_bar(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>) {
    let (r, f) = (v.rects, &g.fonts);
    let bar = rect(r.area.left, r.area.top, r.area.right, r.canvas.top);
    p.fill(bar, rgba(BG, 1.0));
    p.fill(rect(bar.left, bar.bottom - 1.0, bar.right, bar.bottom), rgba(BORDER, 1.0));
    p.text(&v.scene.title, &f.bold, r.title, rgba(TEXT, 1.0));
    for &(hit, b) in &r.buttons {
        let (on, text, color) = match hit {
            Hit::Player(i) => {
                let player = &v.scene.players[i];
                (v.visible.get(i).copied().unwrap_or(true), player.name.as_str(), Some(player.color))
            }
            Hit::Layer(layer) => (v.layers.is_on(layer), layer.label(), None),
            _ => continue,
        };
        let radius = (b.bottom - b.top) / 2.0;
        p.fill_round(b, radius, rgba(if on || v.hover == Some(hit) { CARD_HOVER } else { CARD }, 1.0));
        p.stroke_round(inset(b), radius, rgba(if on { ACCENT } else { BORDER }, if on { 0.55 } else { 1.0 }), 1.0);
        let ink = rgba(if on { TEXT } else { MUTED }, 1.0);
        if let Some(color) = color {
            p.circle(b.left + 14.0, f32::midpoint(b.top, b.bottom), 4.5, rgba(lighter(color), if on { 1.0 } else { 0.4 }));
            p.text(text, &f.small, rect(b.left + 24.0, b.top, b.right - 8.0, b.bottom), ink);
        } else {
            centered(p, g, text, &f.small, b, ink);
        }
    }
}

/// A step as it is told: its number and what it makes.
fn step_label(step: &Step) -> String {
    let name = s::item_label(step.item, step.level);
    if step.number > 0 { format!("{}. {name}", step.number) } else { name }
}

/// What a step is drawn with: a scout is a worker.
fn picture_of(step: &Step, race: Race) -> Item {
    if step.item == Item::Scout { Item::Unit(replay::data::worker(race)) } else { step.item }
}

/// When a scout left and arrives, how far and between which places.
fn scout_lines(trip: Option<&Trip>, left: u32) -> Vec<String> {
    let t = s::tr();
    let ends = trip.and_then(|trip| Some((trip, trip.legs.first()?.points.first()?, trip.end()?)));
    let Some((trip, from, to)) = ends else {
        return vec![fill(t.big_map_scout_left, &[&s::moment(left)]), t.big_map_scout_no_way.to_owned()];
    };
    let length: f32 = trip.legs.iter().map(super::Leg::length).sum();
    vec![
        fill(t.big_map_scout_times, &[&s::moment(trip.left), &s::moment(trip.arrival())]),
        fill(t.big_map_scout_way, &[&from.x, &from.y, &to.x, &to.y]),
        fill(t.big_map_scout_length, &[&s::decimal(f64::from(length) / f64::from(TILE_SIZE), 0)]),
    ]
}

/// When a building was made, and where.
fn building_lines(building: &Building) -> Vec<String> {
    let (t, site) = (s::tr(), &building.site);
    let (columns, rows) = building.tiles();
    let mut lines = vec![if site.event.is_none() && !site.landed {
        t.big_map_start_building.to_owned()
    } else if site.landed {
        fill(t.big_map_landed, &[&s::moment(site.from)])
    } else {
        fill(t.big_map_times, &[&s::moment(site.from), &s::moment(site.done)])
    }];
    if building.approximate {
        lines.push(t.big_map_approximate.to_owned());
    } else {
        lines.push(fill(t.big_map_tile, &[&site.tile.x, &site.tile.y, &columns, &rows]));
    }
    if site.deduced {
        lines.push(t.big_map_deduced.to_owned());
    }
    if let Some(until) = site.until {
        lines.push(fill(t.big_map_gone, &[&s::moment(until)]));
    }
    lines
}

/// What is chosen: its step, when, where.
fn paint_details(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>, b: D2D_RECT_F) {
    let (t, f) = (s::tr(), &g.fonts);
    p.fill_round(b, 8.0, rgba(CARD, 0.97));
    p.stroke_round(inset(b), 8.0, rgba(BORDER, 1.0), 1.0);
    let Some(step) = v.chosen.and_then(|key| v.scene.step_of(key)) else {
        paint_wrapped_in(p, g, t.big_map_choose, rect(b.left + 12.0, b.top + 12.0, b.right - 12.0, b.bottom - 8.0), &f.small, MUTED);
        return;
    };
    let player = &v.scene.players[step.player];
    let icon = rect(b.left + 10.0, b.top + 10.0, b.left + 50.0, b.top + 50.0);
    item_image(p, picture_of(step, player.race), icon, player.color, 1.0);
    p.text(&step_label(step), &f.bold, rect(b.left + 58.0, b.top + 10.0, b.right - 8.0, b.top + 30.0), rgba(TEXT, 1.0));
    p.circle(b.left + 63.0, b.top + 41.0, 4.5, rgba(lighter(player.color), 1.0));
    p.text(&player.name, &f.small, rect(b.left + 74.0, b.top + 31.0, b.right - 8.0, b.top + 50.0), rgba(MUTED, 1.0));
    let mut lines = match v.scene.building_of(step.key(), v.state.frame()) {
        _ if step.item == Item::Scout => scout_lines(v.scene.trip_of(step.key()), step.frame),
        Some(building) => building_lines(building),
        None => vec![fill(t.big_map_times, &[&s::moment(step.frame), &s::moment(step.done)])],
    };
    if let Some(unit) = v.scene.unit_of(step.key()) {
        lines.push(if unit.rallied { fill(t.big_map_rally, &[&unit.at.x, &unit.at.y]) } else { t.big_map_no_rally.to_owned() });
    }
    for (i, line) in lines.iter().enumerate() {
        let y = b.top + 58.0 + i as f32 * 20.0;
        p.text(line, &f.small, rect(b.left + 12.0, y, b.right - 6.0, y + 20.0), rgba(TEXT, 0.9));
    }
    if let Some(&(_, link)) = v.rects.buttons.iter().find(|(h, _)| *h == Hit::ToTimeline) {
        if v.hover == Some(Hit::ToTimeline) {
            p.fill_round(link, 4.0, rgba(CARD_HOVER, 1.0));
        }
        p.text(t.big_map_to_timeline, &f.small, rect(link.left + 6.0, link.top, link.right + 4.0, link.bottom), rgba(ACCENT, 1.0));
    }
}

/// The steps up to the moment shown, the last first, with their numbers.
fn paint_list(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>) {
    let (r, f, t) = (v.rects, &g.fonts, s::tr());
    let title = fill(t.big_map_built, &[&clock(v.state.frame()), &r.rows.len()]);
    p.text(&title, &f.section, r.list_title, rgba(MUTED, 1.0));
    p.clip(r.list);
    for (k, &i) in r.rows.iter().enumerate() {
        let y = r.list.top + k as f32 * ROW_H - v.state.list_scroll;
        if y + ROW_H < r.list.top || y > r.list.bottom {
            continue;
        }
        let step = &v.scene.steps[i];
        let b = rect(r.list.left + 8.0, y, r.list.right - 10.0, y + ROW_H - 1.0);
        if v.chosen == Some(step.key()) || v.is_pointed(step.key()) {
            p.fill_round(b, 5.0, rgba(CARD_HOVER, 1.0));
        }
        let color = v.scene.players[step.player].color;
        p.fill_round(rect(b.left, b.top + 5.0, b.left + 3.0, b.bottom - 5.0), 1.5, rgba(lighter(color), 1.0));
        if step.number > 0 {
            p.text(&step.number.to_string(), &f.small_right, rect(b.left + 4.0, b.top, b.left + 31.0, b.bottom), rgba(MUTED, 1.0));
        }
        let icon = rect(b.left + 36.0, b.top + 2.0, b.left + 59.0, b.top + 25.0);
        // What is not finished yet, or is gone, is faint.
        let now = v.state.frame();
        let there = now >= step.done && step.end.is_none_or(|end| now < end);
        let picture = picture_of(step, v.scene.players[step.player].race);
        item_image(p, picture, icon, color, if there { 1.0 } else { UNFINISHED });
        let approximate = v.scene.building_of(step.key(), now).is_some_and(|b| b.approximate);
        let name = format!("{}{}", if approximate { "≈ " } else { "" }, s::item_label(step.item, step.level));
        p.text(&name, &f.small, rect(b.left + 66.0, b.top, b.right - 44.0, b.bottom), rgba(if there { TEXT } else { MUTED }, 1.0));
        if step.event.is_some() {
            p.text(&clock(step.frame), &f.small_right, rect(b.right - 50.0, b.top, b.right - 6.0, b.bottom), rgba(MUTED, 1.0));
        }
    }
    p.unclip();
    // Told at the foot of the list, over the last rows.
    if v.scene.placeless > 0 {
        let b = rect(r.list.left, r.list.bottom - 24.0, r.list.right, r.list.bottom);
        p.fill(b, rgba(PANEL, 0.96));
        let text = fill(t.big_map_placeless, &[&v.scene.placeless]);
        p.text(&text, &f.small, rect(b.left + PAD, b.top, b.right, b.bottom), rgba(FAINT, 1.0));
    }
}

/// The time bar: a mark for each building, in its player's colour, and the moment shown.
fn paint_time(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>) {
    let (r, f) = (v.rects, &g.fonts);
    let b = r.time;
    p.fill(b, rgba(PANEL, 1.0));
    p.fill(rect(b.left, b.top, b.right, b.top + 1.0), rgba(BORDER, 1.0));
    for &(hit, b) in &r.buttons {
        let on = v.hover == Some(hit);
        match hit {
            Hit::Play => {
                p.fill_round(b, 16.0, rgba(ACCENT, if on { 0.45 } else { 0.28 }));
                p.text(if v.state.playing { ICON_PAUSE } else { ICON_PLAY }, &f.icons, b, rgba(TEXT, 1.0));
            }
            Hit::Speed => {
                p.fill_round(b, 13.0, rgba(if on { CARD_HOVER } else { CARD }, 1.0));
                p.stroke_round(inset(b), 13.0, rgba(BORDER, 1.0), 1.0);
                centered(p, g, &format!("×{}", v.state.speed()), &f.small, b, rgba(TEXT, 1.0));
            }
            _ => {}
        }
    }
    p.text(&clock(v.state.frame()), &f.bold, r.clock, rgba(TEXT, 1.0));
    let (track, end) = (r.track, v.scene.end.max(1) as f32);
    let x = |frame: f32| track.left + (track.right - track.left) * (frame / end).clamp(0.0, 1.0);
    let line = track.bottom - 10.0;
    let now = x(v.state.moment);
    p.fill_round(rect(track.left, line - 2.0, track.right, line + 2.0), 2.0, rgba(BORDER, 1.0));
    p.fill_round(rect(track.left, line - 2.0, now, line + 2.0), 2.0, rgba(ACCENT, 1.0));
    // A row of marks for each of the first players; those of a crowd share the last one.
    let rows = v.scene.players.len().clamp(1, 3);
    let height = (line - 6.0 - track.top) / rows as f32;
    for building in v.scene.buildings.iter().filter(|b| b.site.event.is_some() && !b.site.landed) {
        if !v.visible.get(building.player).copied().unwrap_or(true) {
            continue;
        }
        let at = x(building.site.from as f32);
        let top = track.top + building.player.min(rows - 1) as f32 * height;
        let gone = building.site.from as f32 <= v.state.moment;
        let color = lighter(v.scene.players[building.player].color);
        p.fill(rect(at - 1.0, top, at + 1.0, top + height - 2.0), rgba(color, if gone { 1.0 } else { 0.4 }));
    }
    p.circle(now, line, 7.0, rgba(if v.hover == Some(Hit::Track) { WHITE } else { ACCENT }, 1.0));
    if v.hover == Some(Hit::Track) {
        let text = clock(r.frame_at(v.mouse.0, v.scene.end) as u32);
        let at = v.mouse.0.clamp(track.left + 20.0, track.right - 20.0);
        let b = rect(at - 22.0, b.top - 24.0, at + 22.0, b.top - 4.0);
        p.fill_round(b, 4.0, rgba(TOOLTIP, 1.0));
        p.text(&text, &f.small_center, b, rgba(TEXT, 1.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_never_enlarged_before_the_largest() {
        for (tile, pixels) in [(5.0, 8), (8.0, 8), (8.5, 16), (30.0, 32), (33.0, 64), (128.0, 64)] {
            assert_eq!(TILE_PIXELS >> level_for(tile), pixels, "{tile}");
        }
    }
}
