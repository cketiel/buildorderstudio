//! The distances between the places that matter, seen from one of them: from the main or the natural of a start
//! location to every other, for the unit chosen, with its way over the map.
//!
//! ```text
//! ┌ FROM ─────────────────── Swap ┐
//! │ (7) cketiel  (1) enemy  (5)   │ the start location
//! │ [Main x, y]  [Natural x, y]   │ and its place
//! │ TO           tiles       time │
//! │ (1) Natural [x, y]  tiles  s  │ every other place
//! │ …                             │
//! │ race · units · upgrade        │
//! │ Exact | Speed only            │
//! │ the trip chosen               │
//! ```
//!
//! The trips were measured (`maps::Routes`). On a map without them, only a unit that flies can be told: it goes
//! in a straight line, and what its start takes is known. A trip that is not known is said to be so.

use maps::{Routes, Spot, Stop};
use replay::build_order::Item;
use replay::data;
use replay::effects::{self, Faster, Speed};
use replay::game_types::UnitFlags;
use replay::header::Race;
use replay::ids::UnitType;
use replay::position::{Position, TILE_SIZE};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

use super::paint::{Shown, inset, overlaps};
use super::{Hit, Projection, Scene, scene};
use crate::i18n::fill;
use crate::platform::gfx::{Gfx, Painter, rect, rgba};
use crate::strings as s;
use crate::ui::shell::paint_wrapped_in;
use crate::ui::theme::{ACCENT, AIR, BG, BORDER, CARD, CARD_HOVER, GROUND, MUTED, PANEL, SHADOW, TEXT, TOOLTIP, WARNING, WHITE};
use crate::ui::view::{centered, item_image, lighter};

/// Width of the form, and what it leaves free around it.
pub(super) const WIDTH: f32 = 344.0;
pub(super) const MARGIN: f32 = 12.0;
const PAD: f32 = 12.0;
/// Room the form takes beside the map.
pub(super) const ROOM: f32 = WIDTH + 2.0 * MARGIN;
/// Heights of its rows.
const TITLE_H: f32 = 24.0;
const CHIP_H: f32 = 26.0;
const PLACE_H: f32 = 25.0;
const BUTTON_H: f32 = 24.0;
const RESULT_H: f32 = 136.0;
const LINE_H: f32 = 18.0;
const GAP: f32 = 8.0;
/// Where the columns of the list end, from its right.
const LENGTH_RIGHT: f32 = 98.0;
const TIME_RIGHT: f32 = 8.0;
/// The most a chip takes.
const MAX_CHIP: f32 = 150.0;
/// The fewest places listed at once, however low the window is.
const MIN_PLACES: usize = 3;
/// Radius of the circle with the hour of a start location.
const BADGE: f32 = 9.5;
/// How near a place is clicked, and how far under it its name goes.
const MARK_REACH: f32 = 14.0;
const NAME_BELOW: f32 = 21.0;
/// The room for each unit, and for the picture that tells those that fly from the rest.
const UNIT_SIDE: f32 = 35.0;
const KIND_W: f32 = 30.0;

const ICON_AIR: &str = "\u{E709}";
const ICON_GROUND: &str = "\u{E805}";

/// Units to choose from, by race, in the order of the game's buildings.
const TERRAN: [UnitType; 12] = [
    UnitType::SCV,
    UnitType::MARINE,
    UnitType::FIREBAT,
    UnitType::MEDIC,
    UnitType::VULTURE,
    UnitType::SIEGE_TANK,
    UnitType::GOLIATH,
    UnitType::WRAITH,
    UnitType::DROPSHIP,
    UnitType::SCIENCE_VESSEL,
    UnitType::VALKYRIE,
    UnitType::BATTLECRUISER,
];
const ZERG: [UnitType; 13] = [
    UnitType::DRONE,
    UnitType::OVERLORD,
    UnitType::ZERGLING,
    UnitType::HYDRALISK,
    UnitType::LURKER,
    UnitType::MUTALISK,
    UnitType::SCOURGE,
    UnitType::QUEEN,
    UnitType::GUARDIAN,
    UnitType::DEVOURER,
    UnitType::DEFILER,
    UnitType::ULTRALISK,
    UnitType::INFESTED_TERRAN,
];
const PROTOSS: [UnitType; 13] = [
    UnitType::PROBE,
    UnitType::ZEALOT,
    UnitType::DRAGOON,
    UnitType::HIGH_TEMPLAR,
    UnitType::DARK_TEMPLAR,
    UnitType::ARCHON,
    UnitType::REAVER,
    UnitType::SHUTTLE,
    UnitType::OBSERVER,
    UnitType::CORSAIR,
    UnitType::SCOUT,
    UnitType::CARRIER,
    UnitType::ARBITER,
];
const RACES: [Race; 3] = [Race::Terran, Race::Zerg, Race::Protoss];

fn units_of(race: Race) -> &'static [UnitType] {
    match race {
        Race::Terran => &TERRAN,
        Race::Zerg => &ZERG,
        Race::Protoss | Race::Other(_) => &PROTOSS,
    }
}

/// The unit shown first for a race: its first soldier.
fn first_soldier(race: Race) -> UnitType {
    match race {
        Race::Terran => UnitType::MARINE,
        Race::Zerg => UnitType::ZERGLING,
        Race::Protoss | Race::Other(_) => UnitType::ZEALOT,
    }
}

/// A start location of the map, with its natural.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Start {
    /// Number of its base in the table, when the map is there.
    pub base: Option<u8>,
    /// The hour it is at on a clock face: how players name it.
    pub clock: u8,
    pub main: Position,
    pub natural: Option<Position>,
    /// The player that starts there.
    pub owner: Option<Owner>,
}

/// The player of a start location.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Owner {
    pub name: String,
    pub color: u32,
}

impl Start {
    fn at(&self, spot: Spot) -> Option<Position> {
        if spot == Spot::Main { Some(self.main) } else { self.natural }
    }

    fn color(&self) -> u32 {
        self.owner.as_ref().map_or(MUTED, |o| lighter(o.color))
    }
}

/// One of the places trips join: which start location, by its index in the scene, and which of its two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Place {
    start: usize,
    spot: Spot,
}

/// A trip, from a place to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Ends {
    from: Place,
    to: Place,
}

/// What is chosen in the form; the same for every file. The players' start locations are the first ones of a
/// scene, so the choice is about the same players in the next.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Choice {
    from: Place,
    to: Place,
    /// The race whose units are listed; the first player's own until one is chosen.
    race: Option<Race>,
    unit: Option<UnitType>,
    faster: bool,
    /// Tell only what the length and the top speed say.
    speed_only: bool,
    /// Places of the list over the first one seen.
    scroll: usize,
}

impl Default for Choice {
    /// From the main of the first player to the natural of the second.
    fn default() -> Self {
        let (from, to) = (Place { start: 0, spot: Spot::Main }, Place { start: 1, spot: Spot::Natural });
        Choice { from, to, race: None, unit: None, faster: false, speed_only: false, scroll: 0 }
    }
}

/// A control of the form.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Control {
    /// The start location seen from.
    Start(usize),
    /// Which of its two places.
    From(Spot),
    To(Place),
    /// The end of the trip becomes its beginning.
    Swap,
    Race(Race),
    Unit(UnitType),
    Faster,
    SpeedOnly(bool),
}

impl Choice {
    /// Follows a click on the form.
    pub(crate) fn pick(&mut self, control: Control, scene: &Scene) {
        if let Some(ends) = self.ends(&scene.starts) {
            (self.from, self.to) = (ends.from, ends.to);
        }
        match control {
            Control::Start(start) => {
                let has_spot = scene.starts.get(start).is_some_and(|s| s.at(self.from.spot).is_some());
                self.leave_from(Place { start, spot: if has_spot { self.from.spot } else { Spot::Main } });
            }
            Control::From(spot) => self.leave_from(Place { spot, ..self.from }),
            Control::To(place) => {
                if self.from == place {
                    self.from = self.to;
                }
                self.to = place;
            }
            Control::Swap => (self.from, self.to) = (self.to, self.from),
            Control::Race(race) => {
                (self.race, self.unit) = (Some(race), None);
            }
            Control::Unit(unit) => self.unit = Some(unit),
            Control::Faster => self.faster = !self.faster,
            Control::SpeedOnly(on) => self.speed_only = on,
        }
    }

    /// Leaves from the place of a control, if it is one.
    pub(crate) fn pick_origin(&mut self, control: Control, scene: &Scene) {
        if let (Control::To(place), Some(ends)) = (control, self.ends(&scene.starts)) {
            (self.from, self.to) = (ends.from, ends.to);
            self.leave_from(place);
        }
    }

    /// The place left takes the other end, if the new one is where the trip went.
    fn leave_from(&mut self, place: Place) {
        if self.to == place {
            self.to = self.from;
        }
        self.from = place;
    }

    /// Moves the list of places by some rows; `hidden` are those that do not fit.
    pub(crate) fn scroll(&mut self, rows: isize, hidden: usize) {
        self.scroll = self.scroll.min(hidden).saturating_add_signed(rows).min(hidden);
    }

    /// The trip chosen, on the map shown: a place it does not have gives way to one it has. `None` with fewer
    /// than two places.
    fn ends(&self, starts: &[Start]) -> Option<Ends> {
        let known = |place: Place| starts.get(place.start).is_some_and(|start| start.at(place.spot).is_some());
        let main = |place: Place| Place { spot: Spot::Main, ..place };
        let or_main = |place: Place| [place, main(place)].into_iter().find(|&p| known(p));
        let from = or_main(self.from).or_else(|| places(starts).next())?;
        let to = or_main(self.to).filter(|&to| to != from).or_else(|| destinations(starts, from).first().copied())?;
        Some(Ends { from, to })
    }

    fn race(&self, scene: &Scene) -> Race {
        self.race.or_else(|| scene.players.first().map(|p| p.race)).unwrap_or(Race::Protoss)
    }

    fn unit(&self, scene: &Scene) -> UnitType {
        let race = self.race(scene);
        // Without measured trips, only what flies has something to tell.
        let is_measured = Routes::of(scene.terrain.id()).is_some();
        let first_flyer = || units_of(race).iter().copied().find(|&unit| flies(unit)).filter(|_| !is_measured);
        self.unit.or_else(first_flyer).unwrap_or_else(|| first_soldier(race))
    }

    /// The upgrade in use, if the unit has one for its speed.
    fn upgrade(&self, unit: UnitType) -> Option<&'static Faster> {
        upgrade_of(unit).filter(|_| self.faster)
    }
}

/// Every place of the map.
fn places(starts: &[Start]) -> impl Iterator<Item = Place> {
    (0..starts.len())
        .flat_map(|start| [Spot::Main, Spot::Natural].map(|spot| Place { start, spot }))
        .filter(|place| starts[place.start].at(place.spot).is_some())
}

/// Where a trip from a place can go: the other place of its base first, then those of the rest.
fn destinations(starts: &[Start], from: Place) -> Vec<Place> {
    let mut out: Vec<Place> = places(starts).filter(|&place| place != from).collect();
    out.sort_by_key(|place| place.start != from.start);
    out
}

/// The upgrade that makes a unit faster for good; Stim Packs last too little for a trip.
fn upgrade_of(unit: UnitType) -> Option<&'static Faster> {
    effects::motion(unit)?.faster.as_ref().filter(|f| matches!(f.by, Item::Upgrade(_)))
}

fn flies(unit: UnitType) -> bool {
    data::stats(unit).is_some_and(|stats| stats.flags.contains(UnitFlags::FLYER))
}

/// How a trip is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Measured,
    /// Measured from the destination to the origin.
    Reversed,
    /// Worked out from the length, the speed and what the start of a unit that flies takes.
    Reckoned,
}

/// A trip of a unit between two places.
#[derive(Debug, Clone, PartialEq)]
struct Way {
    /// Where it goes; empty when it was not recorded.
    points: Vec<Position>,
    /// Pixels.
    length: f64,
    /// Frames with everything: the start, the turns and the corners.
    exact: u32,
    /// Frames for its length at the top speed.
    direct: u32,
    source: Source,
}

impl Way {
    /// The trip of a unit from a place to another; `None` when it is not known.
    fn new(scene: &Scene, ends: Ends, unit: UnitType, upgrade: Option<&Faster>) -> Option<Way> {
        let place = |place: Place| scene.starts.get(place.start)?.at(place.spot);
        let stop = |place: Place| Some(Stop { base: scene.starts.get(place.start)?.base?, spot: place.spot });
        let speed = upgrade.map_or(effects::motion(unit)?.normal, |f| f.speed);
        let (a, b) = (place(ends.from)?, place(ends.to)?);
        let stops = stop(ends.from).zip(stop(ends.to));
        let routes = Routes::of(scene.terrain.id());
        if flies(unit) {
            let landing = maps::landing(a, b);
            let length = f64::from(scene::distance(a, landing));
            let measured = stops.and_then(|(from, to)| routes?.flight(from, to, unit, upgrade.is_some()));
            let (exact, source) = match measured {
                Some(frames) => (frames, Source::Measured),
                None => (frames_of(speed, length, effects::flight_delay(unit, upgrade.is_some())?), Source::Reckoned),
            };
            return Some(Way { points: vec![a, landing], length, exact, direct: frames_of(speed, length, 0.0), source });
        }
        let (from, to) = stops?;
        let routes = routes?;
        let walk = routes.walk(from, to, unit, upgrade.is_some())?;
        let source = if walk.reversed { Source::Reversed } else { Source::Measured };
        let length = f64::from(walk.length);
        let points = routes.way(from, to, unit).unwrap_or_default();
        Some(Way { points, length, exact: walk.frames, direct: frames_of(speed, length, 0.0), source })
    }

    /// The frames told: all of them, or only those of its length.
    fn frames(&self, choice: &Choice) -> u32 {
        if choice.speed_only { self.direct } else { self.exact }
    }
}

/// Frames a length takes at a speed, and some more.
fn frames_of(speed: Speed, length: f64, more: f64) -> u32 {
    (speed.frames_for(length) + more).round().max(0.0) as u32
}

/// Where the parts of the form go.
pub(super) struct Form {
    pub area: D2D_RECT_F,
    pub controls: Vec<(Hit, D2D_RECT_F)>,
    /// The places the trip can go to.
    pub list: D2D_RECT_F,
    /// How many of them do not fit.
    pub hidden: usize,
}

/// Places the form from the top of `room` on, in its width, and gives its controls.
pub(super) fn layout(g: &Gfx, room: D2D_RECT_F, scene: &Scene, choice: &Choice) -> Form {
    let D2D_RECT_F { left, top, right, bottom } = room;
    let (x0, x1) = (left + PAD, right - PAD);
    let starts = &scene.starts;
    let Some(ends) = choice.ends(starts) else {
        let area = rect(left, top, right, top + 2.0 * PAD + 2.0 * LINE_H);
        return Form { area, controls: Vec::new(), list: D2D_RECT_F::default(), hidden: 0 };
    };
    let mut controls = Vec::new();
    let mut add = |control: Control, b: D2D_RECT_F| controls.push((Hit::Distance(control), b));

    let swap = g.measure(s::tr().ways_swap, &g.fonts.small) + 18.0;
    add(Control::Swap, rect(x1 - swap, top + 6.0, x1, top + 3.0 + TITLE_H));

    // Where from: the start location, then which of its places.
    let (mut x, mut y) = (x0, top + 8.0 + TITLE_H);
    for (start, s) in starts.iter().enumerate() {
        let name = s.owner.as_ref().map_or(0.0, |o| g.measure(&o.name, &g.fonts.small) + 8.0);
        let width = (2.0 * BADGE + 8.0 + name).min(MAX_CHIP);
        if x > x0 && x + width > x1 {
            (x, y) = (x0, y + CHIP_H + 3.0);
        }
        add(Control::Start(start), rect(x, y, x + width, y + CHIP_H));
        x += width + 5.0;
    }
    y += CHIP_H + 5.0;
    let half = (x1 - x0 - 4.0) / 2.0;
    for (i, spot) in [Spot::Main, Spot::Natural].into_iter().enumerate() {
        if starts[ends.from.start].at(spot).is_some() {
            let x = x0 + i as f32 * (half + 4.0);
            add(Control::From(spot), rect(x, y, x + half, y + BUTTON_H));
        }
    }
    y += BUTTON_H + 4.0;

    y += TITLE_H;

    // Where to: as many places as the window has room for.
    let unit = choice.unit(scene);
    let upgrade_h = if upgrade_of(unit).is_some() { BUTTON_H + 2.0 } else { 0.0 };
    let rest = GAP + BUTTON_H + 6.0 + 2.0 * UNIT_SIDE + upgrade_h + 4.0 + BUTTON_H + RESULT_H;
    let all = destinations(starts, ends.from);
    let room = ((bottom - y - rest) / PLACE_H).max(0.0) as usize;
    let shown = all.len().min(room.max(MIN_PLACES));
    let hidden = all.len() - shown;
    let list = rect(left + 6.0, y, right - 6.0, y + shown as f32 * PLACE_H);
    for &place in all.iter().skip(choice.scroll.min(hidden)).take(shown) {
        add(Control::To(place), rect(list.left, y, list.right, y + PLACE_H - 1.0));
        y += PLACE_H;
    }
    y += GAP;

    let width = (x1 - x0) / RACES.len() as f32;
    for (i, race) in RACES.into_iter().enumerate() {
        let x = x0 + i as f32 * width;
        add(Control::Race(race), rect(x, y, x + width - 4.0, y + BUTTON_H));
    }
    y += BUTTON_H + 6.0;
    // What walks in a row, and what flies in the next.
    for is_flyer in [false, true] {
        let row = units_of(choice.race(scene)).iter().filter(|&&unit| flies(unit) == is_flyer);
        for (i, &unit) in row.enumerate() {
            let x = x0 + KIND_W + i as f32 * UNIT_SIDE;
            add(Control::Unit(unit), rect(x, y, x + UNIT_SIDE - 3.0, y + UNIT_SIDE - 3.0));
        }
        y += UNIT_SIDE;
    }
    if upgrade_h > 0.0 {
        add(Control::Faster, rect(x0, y, x1, y + BUTTON_H));
        y += upgrade_h;
    }
    y += 4.0;
    for (i, speed_only) in [false, true].into_iter().enumerate() {
        let x = x0 + i as f32 * (half + 4.0);
        add(Control::SpeedOnly(speed_only), rect(x, y, x + half, y + BUTTON_H));
    }
    y += BUTTON_H;
    Form { area: rect(left, top, right, y + RESULT_H), controls, list, hidden }
}

/// The words of the pointer's help.
pub(super) fn tooltip(control: Control) -> Option<&'static str> {
    let t = s::tr();
    match control {
        Control::Unit(unit) => data::unit(unit).map(|d| d.name),
        Control::Swap => Some(t.ways_swap_tip),
        Control::SpeedOnly(false) => Some(t.ways_exact_tip),
        Control::SpeedOnly(true) => Some(t.ways_speed_only_tip),
        _ => None,
    }
}

fn tiles(pixels: f64) -> String {
    s::decimal(pixels / f64::from(TILE_SIZE), 1)
}

fn spot_name(spot: Spot) -> &'static str {
    let t = s::tr();
    if spot == Spot::Main { t.ways_main } else { t.ways_natural }
}

fn point_text(at: Position) -> String {
    format!("[{}, {}]", at.x, at.y)
}

/// A place and the point units leave from and go to.
fn place_text(starts: &[Start], place: Place) -> String {
    let at = starts.get(place.start).and_then(|s| s.at(place.spot));
    at.map_or_else(String::new, |at| format!("{} {}", spot_name(place.spot), point_text(at)))
}

/// A circle with the hour of a start location, in its player's colour.
fn badge(p: &Painter<'_>, g: &Gfx, start: &Start, at: (f32, f32)) {
    hour(p, g, start, at, start.color());
}

/// A circle with the hour of a start location.
fn hour(p: &Painter<'_>, g: &Gfx, start: &Start, (x, y): (f32, f32), color: u32) {
    p.circle(x, y, BADGE, rgba(color, 1.0));
    let b = rect(x - BADGE, y - BADGE, x + BADGE, y + BADGE);
    centered(p, g, &start.clock.to_string(), &g.fonts.badge, b, rgba(BG, 1.0));
}

/// What tells a unit that flies from one that walks: a colour and a picture.
fn kind_mark(is_flyer: bool) -> (u32, &'static str) {
    if is_flyer { (AIR, ICON_AIR) } else { (GROUND, ICON_GROUND) }
}

/// Draws the form.
pub(super) fn paint(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>, b: D2D_RECT_F) {
    let (t, f, choice, scene) = (s::tr(), &g.fonts, v.distances, v.scene);
    if !v.rects.is_beside {
        p.fill_round(b, 8.0, rgba(PANEL, 0.97));
        p.stroke_round(inset(b), 8.0, rgba(BORDER, 1.0), 1.0);
    }
    let starts = &scene.starts;
    let Some(ends) = choice.ends(starts) else {
        paint_wrapped_in(p, g, t.ways_no_starts, rect(b.left + PAD, b.top + PAD, b.right - PAD, b.bottom - PAD), &f.small, MUTED);
        return;
    };
    p.text(t.ways_from, &f.section, rect(b.left + PAD, b.top + 5.0, b.right, b.top + 4.0 + TITLE_H), rgba(MUTED, 1.0));
    let list = v.rects.ways;
    let head = |right: f32| rect(b.left + PAD, list.top - TITLE_H, right, list.top);
    p.text(t.ways_to, &f.section, head(b.right), rgba(MUTED, 1.0));
    p.text(t.ways_tiles_column, &f.small_right, head(list.right - LENGTH_RIGHT), rgba(MUTED, 1.0));
    p.text(t.ways_time_column, &f.small_right, head(list.right - TIME_RIGHT), rgba(MUTED, 1.0));
    let unit = choice.unit(scene);
    let upgrade = choice.upgrade(unit);
    for &(hit, r) in &v.rects.buttons {
        let Hit::Distance(control) = hit else { continue };
        let hovered = v.hover == Some(hit);
        let button = |on: bool| {
            p.fill_round(r, 5.0, rgba(if on || hovered { CARD_HOVER } else { CARD }, 1.0));
            p.stroke_round(inset(r), 5.0, rgba(if on { ACCENT } else { BORDER }, 1.0), if on { 1.5 } else { 1.0 });
        };
        let middle = f32::midpoint(r.top, r.bottom);
        match control {
            Control::From(spot) => {
                button(spot == ends.from.spot);
                centered(p, g, &place_text(starts, Place { spot, ..ends.from }), &f.small, r, rgba(TEXT, 1.0));
            }
            Control::Start(index) => {
                button(index == ends.from.start);
                let start = &starts[index];
                badge(p, g, start, (r.left + 4.0 + BADGE, middle));
                if let Some(owner) = &start.owner {
                    p.text(&owner.name, &f.small, rect(r.left + 2.0 * BADGE + 9.0, r.top, r.right - 4.0, r.bottom), rgba(TEXT, 1.0));
                }
            }
            Control::To(place) => {
                if place == ends.to || hovered {
                    p.fill_round(r, 5.0, rgba(CARD_HOVER, 1.0));
                }
                if place == ends.to {
                    p.stroke_round(inset(r), 5.0, rgba(ACCENT, 1.0), 1.5);
                }
                badge(p, g, &starts[place.start], (r.left + 8.0 + BADGE, middle));
                let x = r.left + 2.0 * BADGE + 15.0;
                p.text(&place_text(starts, place), &f.small, rect(x, r.top, r.right, r.bottom), rgba(TEXT, 1.0));
                let way = Way::new(scene, Ends { to: place, ..ends }, unit, upgrade);
                let (length, time) = way.map_or_else(
                    || ("—".to_owned(), t.ways_not_measured.to_owned()),
                    |way| (tiles(way.length), s::trip_time(way.frames(&choice))),
                );
                p.text(&length, &f.small_right, rect(x, r.top, r.right - LENGTH_RIGHT, r.bottom), rgba(MUTED, 1.0));
                p.text(&time, &f.small_right, rect(x, r.top, r.right - TIME_RIGHT, r.bottom), rgba(TEXT, 1.0));
            }
            Control::Swap => {
                button(false);
                centered(p, g, t.ways_swap, &f.small, r, rgba(TEXT, 1.0));
            }
            Control::Race(race) => {
                button(race == choice.race(scene));
                let name = match race {
                    Race::Terran => "Terran",
                    Race::Zerg => "Zerg",
                    Race::Protoss | Race::Other(_) => "Protoss",
                };
                centered(p, g, name, &f.small, r, rgba(TEXT, 1.0));
            }
            Control::Unit(kind) => {
                let color = kind_mark(flies(kind)).0;
                p.fill_round(r, 5.0, rgba(if kind == unit || hovered { CARD_HOVER } else { CARD }, 1.0));
                p.stroke_round(inset(r), 5.0, rgba(color, if kind == unit { 1.0 } else { 0.3 }), if kind == unit { 2.0 } else { 1.0 });
                let owner = starts[ends.from.start].owner.as_ref().or_else(|| starts.first()?.owner.as_ref());
                let side = rect(r.left + 3.0, r.top + 3.0, r.right - 3.0, r.bottom - 3.0);
                item_image(p, Item::Unit(kind), side, owner.map_or(ACCENT, |o| o.color), 1.0);
            }
            Control::Faster => {
                let side = rect(r.left, r.top + 5.0, r.left + 14.0, r.top + 19.0);
                p.fill_round(side, 3.0, rgba(if choice.faster { ACCENT } else { CARD }, 1.0));
                p.stroke_round(inset(side), 3.0, rgba(if hovered { TEXT } else { BORDER }, 1.0), 1.0);
                if let Some(faster) = upgrade_of(unit) {
                    let text = fill(t.ways_with, &[&s::item_label(faster.by, 0)]);
                    p.text(&text, &f.small, rect(r.left + 22.0, r.top, r.right, r.bottom), rgba(TEXT, 1.0));
                }
            }
            Control::SpeedOnly(on) => {
                button(on == choice.speed_only);
                centered(p, g, if on { t.ways_speed_only } else { t.ways_exact }, &f.small, r, rgba(TEXT, 1.0));
            }
        }
    }
    paint_kinds(p, g, v, b);
    paint_scroll(p, v);
    paint_result(p, g, v, ends, rect(b.left + PAD, b.bottom - RESULT_H + 8.0, b.right - PAD, b.bottom - 4.0));
}

/// The pictures beside the rows of units: one walks, the other flies.
fn paint_kinds(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>, form: D2D_RECT_F) {
    for is_flyer in [false, true] {
        let first = v.rects.buttons.iter().find(|(hit, _)| matches!(hit, Hit::Distance(Control::Unit(unit)) if flies(*unit) == is_flyer));
        if let Some(&(_, r)) = first {
            let (color, icon) = kind_mark(is_flyer);
            p.text(icon, &g.fonts.icons_big, rect(form.left + PAD - 4.0, r.top, r.left - 2.0, r.bottom), rgba(color, 1.0));
        }
    }
}

/// How much of the list of places is seen, when it does not fit.
fn paint_scroll(p: &Painter<'_>, v: &Shown<'_>) {
    let (list, hidden) = (v.rects.ways, v.rects.hidden_ways);
    if hidden == 0 {
        return;
    }
    let height = list.bottom - list.top;
    let shown = height / PLACE_H;
    let row = height / (shown + hidden as f32);
    let top = list.top + v.distances.scroll.min(hidden) as f32 * row;
    p.fill_round(rect(list.right, list.top, list.right + 3.0, list.bottom), 1.5, rgba(CARD, 1.0));
    p.fill_round(rect(list.right, top, list.right + 3.0, top + shown * row), 1.5, rgba(MUTED, 1.0));
}

/// The unit, its speed and its trip.
fn paint_result(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>, ends: Ends, b: D2D_RECT_F) {
    let (t, f, choice) = (s::tr(), &g.fonts, v.distances);
    let unit = choice.unit(v.scene);
    let upgrade = choice.upgrade(unit);
    // A little room under the unit.
    let line = |i: usize| {
        let top = b.top + i as f32 * LINE_H + if i > 0 { 5.0 } else { 0.0 };
        rect(b.left, top, b.right, top + LINE_H)
    };
    let (color, icon) = kind_mark(flies(unit));
    let kind = if flies(unit) { t.ways_flies } else { t.ways_walks };
    let first = line(0);
    let mark = rect(b.left, first.top, b.left + g.measure(kind, &f.small) + 30.0, first.bottom);
    p.fill_round(mark, LINE_H / 2.0, rgba(color, 0.18));
    p.text(icon, &f.icons, rect(mark.left + 4.0, mark.top, mark.left + 20.0, mark.bottom), rgba(color, 1.0));
    p.text(kind, &f.small, rect(mark.left + 22.0, mark.top, mark.right, mark.bottom), rgba(color, 1.0));
    if let (Some(motion), Some(d)) = (effects::motion(unit), data::unit(unit)) {
        let speed: Speed = upgrade.map_or(motion.normal, |f| f.speed);
        let text = format!("{} · {}", d.name, crate::ui::editor::speed_text(speed));
        p.text(&text, &f.small, rect(mark.right + 8.0, first.top, b.right, first.bottom), rgba(TEXT, 1.0));
    }
    let Some(way) = Way::new(v.scene, ends, unit, upgrade) else {
        let note = if Routes::of(v.scene.terrain.id()).is_none() { t.ways_no_map } else { t.ways_unknown };
        paint_wrapped_in(p, g, note, rect(b.left, line(1).top + 4.0, b.right, b.bottom), &f.small, WARNING);
        return;
    };
    let time = fill(t.ways_time, &[&s::trip_seconds(way.frames(&choice)), &way.frames(&choice)]);
    p.text(&time, &f.bold, line(1), rgba(TEXT, 1.0));
    p.text(&fill(t.ways_length, &[&way.length.round(), &tiles(way.length)]), &f.small_right, line(1), rgba(TEXT, 1.0));
    let more = i64::from(way.exact) - i64::from(way.direct);
    let told = if choice.speed_only {
        fill(t.ways_whole, &[&s::trip_time(way.exact)])
    } else {
        let sign = if more < 0 { "−" } else { "+" };
        let more = u32::try_from(more.unsigned_abs()).unwrap_or(u32::MAX);
        fill(t.ways_parts, &[&s::trip_time(way.direct), &format!("{sign}{}", s::trip_time(more))])
    };
    p.text(&told, &f.small, line(2), rgba(MUTED, 1.0));
    let mut next = 3;
    if let (Some(&from), Some(&to)) = (way.points.first(), way.points.last()) {
        p.text(&fill(t.ways_points, &[&point_text(from), &point_text(to)]), &f.small, line(next), rgba(MUTED, 1.0));
        next += 1;
    }
    let note = match way.source {
        Source::Reckoned => t.ways_reckoned,
        Source::Reversed => t.ways_reversed,
        Source::Measured if way.points.is_empty() => t.ways_no_drawing,
        Source::Measured => t.ways_measured,
    };
    paint_wrapped_in(p, g, note, rect(b.left, line(next).top, b.right, b.bottom), &f.small, MUTED);
}

/// Draws the way chosen over the map, that under the pointer in the form, and the places.
pub(super) fn paint_ways(p: &Painter<'_>, g: &Gfx, v: &Shown<'_>, view: Projection) {
    let (choice, starts) = (v.distances, &v.scene.starts);
    let Some(ends) = choice.ends(starts) else { return };
    let unit = choice.unit(v.scene);
    let at = |place: Position| (view.x(place.x as f32), view.y(place.y as f32));
    let trip = |ends: Ends| Way::new(v.scene, ends, unit, choice.upgrade(unit));
    let color = kind_mark(flies(unit)).0;
    // What flies goes in dashes, what walks in a whole line.
    let draw = |way: &Way, color: u32, width: f32| {
        for (color, opacity, width) in [(SHADOW, 0.55, width + 3.0), (color, 1.0, width)] {
            for w in way.points.windows(2) {
                let (a, b) = (at(w[0]), at(w[1]));
                if flies(unit) {
                    p.dashed(a.0, a.1, b.0, b.1, rgba(color, opacity), width);
                } else {
                    p.line(a.0, a.1, b.0, b.1, rgba(color, opacity), width);
                }
            }
        }
    };
    let pointed = match v.hover {
        Some(Hit::Distance(Control::To(place))) if place != ends.to => Some(place),
        _ => None,
    };
    if let Some(way) = pointed.and_then(|to| trip(Ends { to, ..ends })) {
        draw(&way, MUTED, 1.8);
    }
    let way = trip(ends);
    if let Some(way) = &way {
        draw(way, color, 3.0);
        if let [.., before, last] = way.points[..] {
            arrow(p, at(before), at(last), color);
        }
    }
    // The trip chosen is named first: a name that would cover another is left out until the map is nearer.
    let mut taken: Vec<D2D_RECT_F> = Vec::new();
    if let Some((way, (x, y))) = way.as_ref().and_then(|w| Some((w, at(middle(&w.points)?)))) {
        let text = format!("{} · {}", s::trip_time(way.frames(&choice)), fill(s::tr().ways_tiles, &[&tiles(way.length)]));
        taken.push(label(p, g, v.rects.canvas, &text, (x, y - 14.0)));
    }
    let mut named: Vec<Place> = places(starts).collect();
    named.sort_by_key(|&place| (place != ends.from && place != ends.to, pointed != Some(place)));
    for place in named {
        let start = &starts[place.start];
        let Some(point) = start.at(place.spot) else { continue };
        let (x, y) = at(point);
        let is_end = place == ends.from || place == ends.to;
        // Without a player, the ends of the trip have its colour.
        let ink = if is_end && start.owner.is_none() { color } else { start.color() };
        if is_end {
            p.circle(x, y, if place.spot == Spot::Main { BADGE } else { 6.5 } + 3.5, rgba(ink, 0.35));
        }
        if place.spot == Spot::Main {
            hour(p, g, start, (x, y), ink);
        } else {
            p.circle(x, y, 6.0, rgba(ink, 1.0));
        }
        p.ring(x, y, if place.spot == Spot::Main { BADGE } else { 6.5 }, rgba(if is_end { WHITE } else { BG }, 0.9), 1.5);
        let text = place_text(starts, place);
        let b = label_place(g, v.rects.canvas, &text, (x, y + NAME_BELOW));
        if is_end || !taken.iter().any(|t| overlaps(t, &b)) {
            taken.push(label(p, g, v.rects.canvas, &text, (x, y + NAME_BELOW)));
        }
    }
}

/// Draws the mains, without any trip.
pub(super) fn paint_mains(p: &Painter<'_>, g: &Gfx, starts: &[Start], view: Projection) {
    for start in starts {
        let at = (view.x(start.main.x as f32), view.y(start.main.y as f32));
        badge(p, g, start, at);
        p.ring(at.0, at.1, BADGE, rgba(WHITE, 0.9), 1.5);
    }
}

/// The place drawn at a point of the window: its mark, or its name when no mark is there.
pub(super) fn place_at(g: &Gfx, starts: &[Start], view: Projection, canvas: D2D_RECT_F, x: f32, y: f32) -> Option<Place> {
    let at = |place: Place| starts[place.start].at(place.spot).map(|at| (view.x(at.x as f32), view.y(at.y as f32)));
    let distance = |place: &Place| at(*place).map_or(f32::MAX, |at| (at.0 - x).hypot(at.1 - y));
    let mark = places(starts).filter(|place| distance(place) <= MARK_REACH).min_by(|a, b| distance(a).total_cmp(&distance(b)));
    let is_named = |place: &Place| {
        let plate = at(*place).map(|at| label_place(g, canvas, &place_text(starts, *place), (at.0, at.1 + NAME_BELOW)));
        plate.is_some_and(|b| super::contains(&b, x, y))
    };
    mark.or_else(|| places(starts).find(is_named))
}

/// Where [`label`] puts its plate.
pub(super) fn label_place(g: &Gfx, canvas: D2D_RECT_F, text: &str, (x, y): (f32, f32)) -> D2D_RECT_F {
    let half = g.measure(text, &g.fonts.small) / 2.0 + 7.0;
    let is_seen = x >= canvas.left && x <= canvas.right;
    let x = if is_seen { x.min(canvas.right - half - 4.0).max(canvas.left + half + 4.0) } else { x };
    rect(x - half, y - 9.0, x + half, y + 9.0)
}

/// Words on a dark plate, centred on a point; if it is on the map, they are whole. Returns the plate.
pub(super) fn label(p: &Painter<'_>, g: &Gfx, canvas: D2D_RECT_F, text: &str, at: (f32, f32)) -> D2D_RECT_F {
    let b = label_place(g, canvas, text, at);
    p.fill_round(b, 5.0, rgba(TOOLTIP, 0.92));
    p.text(text, &g.fonts.small_center, b, rgba(TEXT, 1.0));
    b
}

/// The head of an arrow at the end of a line.
fn arrow(p: &Painter<'_>, from: (f32, f32), to: (f32, f32), color: u32) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length = dx.hypot(dy).max(1.0);
    let (dx, dy) = (dx / length * 12.0, dy / length * 12.0);
    for (x, y) in [(dx - dy * 0.6, dy + dx * 0.6), (dx + dy * 0.6, dy - dx * 0.6)] {
        p.line(to.0, to.1, to.0 - x, to.1 - y, rgba(color, 1.0), 3.0);
    }
}

/// The point halfway along a way.
fn middle(points: &[Position]) -> Option<Position> {
    let whole: f32 = points.windows(2).map(|w| scene::distance(w[0], w[1])).sum();
    let mut left = whole / 2.0;
    for w in points.windows(2) {
        let step = scene::distance(w[0], w[1]);
        if step >= left && step > 0.0 {
            let part = left / step;
            let between = |a: u32, b: u32| (a as f32 + (b as f32 - a as f32) * part) as u32;
            return Some(Position { x: between(w[0].x, w[1].x), y: between(w[0].y, w[1].y) });
        }
        left -= step;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: u32, y: u32) -> Position {
        Position { x, y }
    }

    fn start(clock: u8, natural: bool) -> Start {
        Start { base: None, clock, main: at(u32::from(clock) * 100, 0), natural: natural.then(|| at(0, 100)), owner: None }
    }

    #[test]
    fn every_unit_of_the_form_has_a_speed_and_a_race() {
        for race in RACES {
            for &unit in units_of(race) {
                assert!(effects::motion(unit).is_some(), "{unit:?} has no speed");
                assert_eq!(data::unit(unit).unwrap().race, race, "{unit:?}");
                assert_eq!(effects::flight_delay(unit, false).is_some(), flies(unit), "{unit:?}");
            }
            for is_flyer in [false, true] {
                let row = units_of(race).iter().filter(|&&unit| flies(unit) == is_flyer).count();
                assert!(row as f32 * UNIT_SIDE + KIND_W <= WIDTH - 2.0 * PAD, "{race:?}");
            }
        }
    }

    #[test]
    fn the_middle_is_halfway_along_and_not_between_the_ends() {
        let points = [at(0, 0), at(100, 0), at(100, 100)];
        assert_eq!(middle(&points), Some(at(100, 0)));
        assert_eq!(middle(&points[..1]), None);
    }

    #[test]
    fn stim_packs_are_not_an_upgrade_for_a_trip() {
        assert!(upgrade_of(UnitType::MARINE).is_none());
        assert!(upgrade_of(UnitType::ZEALOT).is_some());
    }

    #[test]
    fn every_other_place_is_a_destination_its_own_base_first() {
        let starts = [start(7, true), start(1, true), start(11, true), start(5, true)];
        let from = Place { start: 2, spot: Spot::Natural };
        let to = destinations(&starts, from);
        assert_eq!(to.len(), 7);
        assert_eq!(to[0], Place { start: 2, spot: Spot::Main });
        assert!(!to.contains(&from));
    }

    #[test]
    fn a_choice_is_kept_only_on_maps_that_have_its_places() {
        let choice = Choice::default();
        let ends = choice.ends(&[start(7, true), start(1, true)]).unwrap();
        assert_eq!((ends.from, ends.to), (choice.from, choice.to));
        // Without naturals, from main to main.
        let ends = choice.ends(&[start(7, false), start(1, false)]).unwrap();
        assert_eq!((ends.to.start, ends.to.spot), (1, Spot::Main));
        let far = Choice { from: Place { start: 3, spot: Spot::Main }, ..choice };
        assert_eq!(far.ends(&[start(7, true), start(1, true)]).unwrap().from.start, 0);
        assert_eq!(choice.ends(&[start(7, false)]), None);
        assert_eq!(choice.ends(&[]), None);
    }

    #[test]
    fn leaving_from_the_destination_goes_back_to_where_it_was() {
        let mut choice = Choice::default();
        let (from, to) = (choice.from, choice.to);
        choice.leave_from(to);
        assert_eq!((choice.from, choice.to), (to, from));
    }

    #[test]
    fn the_list_never_goes_past_its_ends() {
        let mut choice = Choice::default();
        choice.scroll(-1, 4);
        assert_eq!(choice.scroll, 0);
        choice.scroll(9, 4);
        assert_eq!(choice.scroll, 4);
        choice.scroll(-1, 2);
        assert_eq!(choice.scroll, 1);
    }
}
