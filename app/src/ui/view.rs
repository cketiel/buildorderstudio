//! Drawing of the build order viewer: header with the players, toolbar,
//! timeline (common or separate view) and hover tooltip.
//!
//! The viewer fills the document area of the window (see `shell`), which
//! moves the drawing origin to its top-left corner: every coordinate here is
//! relative to the viewer, in logical pixels, and only what is visible gets
//! drawn.
//!
//! The common view's timeline reads the same in both orientations: a central
//! axis with the origin (0:00) at its start, a dashed line and a highlighted
//! mark at every minute, and one dot per order with its exact moment next to
//! it ("0:50 (1197)": game time and frame). Each player has a colour, used
//! for the card outline and stripe, the connector, the dot and the label; the
//! kind of item (worker, unit, building, research) is a small shape on the
//! card, which the filter buttons repeat as a legend, and its colour. A number
//! on the icon tells which one it is (the second Gateway, the third Zealot).
//!
//! Durations use the colour of the kind of item: a dashed line while it is
//! being made, a diamond where it is done.

use replay::build_order::{BuildOrder, Event, Item, MS_PER_FRAME, Source, Status, frame_to_ms};
use replay::data;
use replay::header::Race;
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_COLOR_F};
use windows::Win32::Graphics::DirectWrite::IDWriteTextFormat;

use crate::platform::gfx::{Fonts, Gfx, ICON_DRAW, Painter, rect, rgba};
use crate::strings as s;
pub use crate::ui::layout::SCROLLBAR_W;
use crate::ui::layout::{self, ANCHOR, Card, Category, LABEL_H, LANE, Layout, Options, Orientation, Side, ViewMode};
use crate::ui::menu::Menu;
use crate::ui::theme::*;

/// Height of the viewer header: the title and the file's actions, the
/// folder and the players, and the toolbar on a band of its own.
pub const HEADER_H: f32 = 114.0;
/// Room left at the bottom of the viewer (the status bar belongs to the window).
pub const FOOTER_H: f32 = 0.0;
const TITLE_Y: f32 = 6.0;
/// Second row: the folder on the left, the players on the right.
const PLAYERS_Y: f32 = 40.0;
/// Top of the toolbar band, and the toolbar inside it.
const BAND_Y: f32 = 72.0;
const TOOLBAR_Y: f32 = 79.0;
const TOOLBAR_H: f32 = 28.0;
/// Width of a time mark on the axis.
const PILL_W: f32 = 44.0;
const PILL_H: f32 = 18.0;

/// Display name of a race.
fn race_name(r: Race) -> &'static str {
    match r {
        Race::Zerg => "Zerg",
        Race::Terran => "Terran",
        Race::Protoss => "Protoss",
        Race::Other(_) => "?",
    }
}

/// Game time of a frame as `m:ss`.
pub fn clock(frame: u32) -> String {
    let s = frame_to_ms(frame) / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

/// First frame at or after a game time in seconds.
fn frame_of_second(s: u32) -> u32 {
    (s * 1000).div_ceil(MS_PER_FRAME)
}

/// Colour of a player. Two players with the same in-game colour (possible in
/// custom games) still get different ones.
pub fn pcolor(doc: &BuildOrder, i: usize) -> u32 {
    const ALT: [u32; 4] = [GAME_COLORS[4], GAME_COLORS[2], GAME_COLORS[3], GAME_COLORS[7]];
    let base = |j: usize| player_color(doc.players[j].player.color);
    let same = (0..i).filter(|&j| base(j) == base(i)).count();
    if same == 0 { base(i) } else { ALT[(i + same) % ALT.len()] }
}

// --- Toolbar ------------------------------------------------------------------

/// Card categories the user can toggle.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Filter {
    Workers,
    Units,
    Buildings,
    Research,
    Cancelled,
    /// Orders the game turned down (full queue, no supply, missing requirement).
    Failed,
}

/// What a header button does.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    View(ViewMode),
    Orientation(Orientation),
    Toggle(Filter),
    Durations,
    /// Cycles through [`TIME_LIMITS`].
    TimeLimit,
    ZoomOut,
    ZoomIn,
    ZoomReset,
    /// Shows or hides a player (index into `BuildOrder::players`).
    Player(usize),
    /// Opens a menu of the menu bar.
    Menu(Menu),
    /// Saves the build order (to its file, or asks where).
    Save,
    /// Asks where to save it (a replay: what and where).
    SaveAs,
    /// Opens the print view.
    Print,
    /// Adds the opponent to a one-player build order.
    AddOpponent,
    /// Closes the open variation (back to the main line).
    CloseVariation,
}

/// What the header knows of the open file besides its build order.
#[derive(Clone, Copy, Default)]
pub struct FileInfo {
    /// A `.bo` file (a replay otherwise).
    pub is_bo: bool,
    /// Players the `.bo` holds (1 or 2).
    pub sides: usize,
    /// It has changes not saved yet.
    pub dirty: bool,
    /// A variation is open next to the main line.
    pub variation: bool,
}

/// A variation's badge: a big number next to the step of the line where it
/// starts, with a preview of it.
pub struct Branch {
    /// Variation id ("2.1").
    pub id: String,
    /// Number on the badge.
    pub number: String,
    /// Column and event of the step it starts at.
    pub player: usize,
    pub event: usize,
    pub color: u32,
    /// Preview: its name, what is seen and its first steps.
    pub title: String,
    pub seen: String,
    pub steps: Vec<String>,
    pub total: usize,
}

/// Colours of the variation badges, by their number.
pub const BRANCH_COLORS: [u32; 4] = [0x7f77dd, 0x1d9e75, 0xd85a30, 0xd4537e];
/// Size of a badge.
const BADGE: f32 = 26.0;

/// A positioned header button.
#[derive(Clone, Copy)]
pub struct Button {
    pub r: D2D_RECT_F,
    pub action: Action,
    /// Only the shape is drawn, without the text (short of room).
    pub compact: bool,
}

/// Time limits the time button cycles through, in game seconds (0 = none).
pub const TIME_LIMITS: [u32; 6] = [0, 240, 360, 480, 600, 900];

/// Button text.
fn label(a: Action, o: &Options, doc: Option<&BuildOrder>) -> String {
    let t = s::tr();
    match a {
        Action::View(ViewMode::Common) => t.view_common.into(),
        Action::View(ViewMode::Separate) => t.view_separate.into(),
        Action::Orientation(Orientation::Vertical) => "↕".into(),
        Action::Orientation(Orientation::Horizontal) => "↔".into(),
        Action::Toggle(Filter::Workers) => t.filter_workers.into(),
        Action::Toggle(Filter::Units) => t.filter_units.into(),
        Action::Toggle(Filter::Buildings) => t.filter_buildings.into(),
        Action::Toggle(Filter::Research) => t.filter_research.into(),
        Action::Toggle(Filter::Cancelled) => t.filter_cancelled.into(),
        Action::Toggle(Filter::Failed) => t.filter_failed.into(),
        Action::Durations => t.view_durations.into(),
        Action::TimeLimit => match (o.step_limit, doc) {
            // Following a step limit, the time it reaches.
            (n, Some(d)) if n > 0 => s::time_limit(o.reach(d).map_or(0, |f| (f * MS_PER_FRAME).div_ceil(1000))),
            _ => s::time_limit(o.time_limit),
        },
        Action::ZoomOut => "−".into(),
        Action::ZoomIn => "+".into(),
        Action::ZoomReset => s::zoom(o.zoom),
        Action::Player(i) => doc.and_then(|d| d.players.get(i)).map_or(String::new(), |p| p.player.name.clone()),
        Action::Save => t.btn_save.into(),
        Action::SaveAs => t.btn_save_as.into(),
        Action::Print => t.btn_print.into(),
        Action::AddOpponent => t.btn_add_opponent.into(),
        Action::CloseVariation => format!("\u{2039} {}", t.var_main),
        // Drop-down buttons that group controls when the toolbar is short of room.
        Action::Menu(Menu::Filters) => {
            let on = [o.workers, o.units, o.buildings, o.research, o.cancelled, o.failed].iter().filter(|&&b| b).count();
            format!("{}  {on}/6  ▾", t.filters)
        }
        Action::Menu(_) => {
            let view = if o.mode == ViewMode::Common { t.view_common } else { t.view_separate };
            let arrow = if o.orientation == Orientation::Vertical { "↕" } else { "↔" };
            format!("{view} {arrow}  ▾")
        }
    }
}

/// Tells whether a button shows as active.
///
/// `shown` is the view actually displayed: with more than two visible players
/// the common view is not possible and the separate one is shown instead.
fn active(a: Action, o: &Options, shown: ViewMode) -> bool {
    match a {
        Action::View(m) => shown == m,
        Action::Orientation(or) => o.orientation == or,
        Action::Toggle(Filter::Workers) => o.workers,
        Action::Toggle(Filter::Units) => o.units,
        Action::Toggle(Filter::Buildings) => o.buildings,
        Action::Toggle(Filter::Research) => o.research,
        Action::Toggle(Filter::Cancelled) => o.cancelled,
        Action::Toggle(Filter::Failed) => o.failed,
        Action::Durations => o.durations,
        Action::TimeLimit => o.time_limit != 0 || o.step_limit != 0,
        Action::Player(i) => o.visible.get(i).copied().unwrap_or(true),
        _ => false,
    }
}

/// Width taken by the shape drawn before a button's text.
fn glyph_room(a: Action) -> f32 {
    match a {
        Action::Toggle(f) if f != Filter::Cancelled && f != Filter::Failed => 16.0,
        Action::Durations => 18.0,
        _ => 0.0,
    }
}

/// Toolbar buttons for one grouping step, as (action, width, gap after it,
/// compact), and the widths of the zoom buttons.
type Plan = (Vec<(Action, f32, f32, bool)>, [f32; 3]);

/// Positions the header buttons for the viewer width.
///
/// Every control is always there. When the toolbar is short of room it
/// groups them, in steps: first the filters go into a drop-down button, then
/// the durations button keeps only its shape, then the view and orientation
/// go into another drop-down and the zoom narrows.
///
/// It runs when the size, the language or the replay changes, not on every
/// frame.
pub fn toolbar(g: &Gfx, doc: Option<&BuildOrder>, o: &Options, width: f32, info: FileInfo) -> Vec<Button> {
    let mut out = Vec::new();
    let Some(doc) = doc else { return out };
    let f = &g.fonts;
    let chip = |a: Action| g.measure(&label(a, o, Some(doc)), &f.body) + 24.0 + glyph_room(a);
    // Fixed width (the widest of its labels in the active language), so the
    // button does not jump when the limit changes.
    let limit_w = [0, 5999].iter().map(|&t| g.measure(&s::time_limit(t), &f.body)).fold(0.0, f32::max) + 24.0;
    let filters = [Filter::Workers, Filter::Units, Filter::Buildings, Filter::Research, Filter::Cancelled, Filter::Failed];

    // (action, width, gap after it, compact) for each grouping step.
    let plan = |level: u8| -> Plan {
        let mut v = Vec::new();
        if level < 3 {
            v.push((Action::View(ViewMode::Common), chip(Action::View(ViewMode::Common)), 0.0, false));
            v.push((Action::View(ViewMode::Separate), chip(Action::View(ViewMode::Separate)), 8.0, false));
            v.push((Action::Orientation(Orientation::Vertical), 30.0, 0.0, false));
            v.push((Action::Orientation(Orientation::Horizontal), 30.0, 16.0, false));
        } else {
            v.push((Action::Menu(Menu::Layout), chip(Action::Menu(Menu::Layout)), 8.0, false));
        }
        if level < 1 {
            for (i, flt) in filters.into_iter().enumerate() {
                v.push((Action::Toggle(flt), chip(Action::Toggle(flt)), if i == 5 { 16.0 } else { 6.0 }, false));
            }
        } else {
            v.push((Action::Menu(Menu::Filters), chip(Action::Menu(Menu::Filters)), 8.0, false));
        }
        if level < 2 {
            v.push((Action::Durations, chip(Action::Durations), 6.0, false));
        } else {
            v.push((Action::Durations, 34.0, 6.0, true));
        }
        v.push((Action::TimeLimit, limit_w, 0.0, false));
        let zoom = if level < 3 { [28.0, 64.0, 28.0] } else { [24.0, 54.0, 24.0] };
        (v, zoom)
    };
    let avail = width - 2.0 * layout::PAD;
    let total = |(v, z): &Plan| v.iter().map(|i| i.1 + i.2).sum::<f32>() + 16.0 + z.iter().sum::<f32>();
    let chosen = (0..=3).map(plan).find(|p| total(p) <= avail).unwrap_or_else(|| plan(3));

    let (y0, y1) = (TOOLBAR_Y, TOOLBAR_Y + TOOLBAR_H);
    let mut x = layout::PAD;
    for (a, w, gap, compact) in chosen.0 {
        out.push(Button { r: rect(x, y0, x + w, y1), action: a, compact });
        x += w + gap;
    }
    // Zoom, on the right (or right after the rest if the viewer is very narrow).
    let [zw, pw, _] = chosen.1;
    let mut zx = (width - layout::PAD - zw * 2.0 - pw).max(x + 16.0);
    for (a, w) in [(Action::ZoomOut, zw), (Action::ZoomReset, pw), (Action::ZoomIn, zw)] {
        out.push(Button { r: rect(zx, y0, zx + w, y1), action: a, compact: false });
        zx += w;
    }

    // The file's actions, on the title row, right-aligned: Save first.
    let t = s::tr();
    let mut ax = width - layout::PAD;
    let actions: Vec<(Action, String)> = if info.is_bo {
        vec![(Action::SaveAs, t.btn_save_as.into()), (Action::Print, t.btn_print.into()), (Action::Save, t.btn_save.into())]
    } else {
        vec![(Action::SaveAs, t.btn_save_bo.into()), (Action::Print, t.btn_print.into())]
    };
    for (a, text) in actions {
        let w = g.measure(&text, &f.bold) + 34.0 + if matches!(a, Action::Save | Action::Print) { 18.0 } else { 0.0 };
        ax -= w;
        out.push(Button { r: rect(ax, TITLE_Y + 2.0, ax + w, TITLE_Y + 32.0), action: a, compact: false });
        ax -= 8.0;
    }

    // Players, on the second row, right-aligned; a one-player build order
    // offers to add the opponent after them.
    let mut px = width - layout::PAD;
    if info.variation {
        let w = g.measure(&label(Action::CloseVariation, o, Some(doc)), &f.body) + 26.0;
        px -= w;
        out.push(Button { r: rect(px, PLAYERS_Y, px + w, PLAYERS_Y + 26.0), action: Action::CloseVariation, compact: false });
        px -= 8.0;
    } else if info.is_bo && info.sides < 2 {
        let w = g.measure(t.btn_add_opponent, &f.body) + 26.0;
        px -= w;
        out.push(Button { r: rect(px, PLAYERS_Y, px + w, PLAYERS_Y + 26.0), action: Action::AddOpponent, compact: false });
        px -= 8.0;
    }
    for i in (0..doc.players.len().min(8)).rev() {
        let a = Action::Player(i);
        let name = label(a, o, Some(doc));
        let race = race_name(doc.players[i].player.race);
        let w = (g.measure(&name, &f.bold) + g.measure(&format!("{race} (000)"), &f.small) + 44.0).min(240.0);
        px -= w;
        out.push(Button { r: rect(px, PLAYERS_Y, px + w, PLAYERS_Y + 26.0), action: a, compact: false });
        px -= 8.0;
    }
    out
}

// --- View state, geometry and hit testing -------------------------------------

/// What is under the pointer.
#[derive(Clone, Copy, PartialEq)]
pub enum Hover {
    None,
    /// Index into `Layout::cards`.
    Card(usize),
    /// Index into the header buttons.
    Button(usize),
    Scrollbar,
    /// Index into `ViewState::branches`.
    Branch(usize),
}

/// Everything [`paint`] needs for one frame.
pub struct ViewState<'a> {
    pub doc: Option<&'a BuildOrder>,
    pub layout: &'a Layout,
    pub options: &'a Options,
    pub buttons: &'a [Button],
    /// Number of each item among those of its kind (see `layout::ordinals`).
    pub ordinals: &'a [Vec<u16>],
    /// Steps the view shows of each player.
    pub counts: &'a [u32],
    /// Folder of the open file.
    pub location: &'a str,
    /// Header title of a build order (a replay's is made from its map).
    pub heading: Option<&'a str>,
    /// Selected step of a build order: player and event.
    pub selected: Option<(usize, usize)>,
    /// Scroll offset along the timeline, in logical pixels.
    pub scroll: f32,
    pub hover: Hover,
    /// The scroll bar thumb is being dragged.
    pub dragging: bool,
    /// A popup menu is open.
    pub menu_open: bool,
    /// Pointer position, relative to the viewer.
    pub mouse: (f32, f32),
    /// A step being dragged: its event, where it would go and whether it can.
    pub drop: Option<&'a Drop>,
    pub info: FileInfo,
    /// Badges of the variations that start on the lines shown.
    pub branches: &'a [Branch],
}

/// Where a dragged step would go.
pub struct Drop {
    pub event: usize,
    /// Position along the timeline and the frame it stands for.
    pub t: f32,
    pub frame: u32,
    /// Why it cannot go there (the tech tree), if it cannot.
    pub blocked: Option<String>,
}

/// Length of the visible part of the timeline (or of the columns).
pub fn viewport_len(l: &Layout, width: f32, height: f32) -> f32 {
    if l.horizontal { width } else { (height - HEADER_H - FOOTER_H).max(0.0) }
}

/// Height of the content area between the header and the status bar.
pub fn body_height(height: f32) -> f32 {
    (height - HEADER_H - FOOTER_H).max(0.0)
}

/// Window coordinate along the scrolling direction where the content starts.
pub fn view_origin(l: &Layout) -> f32 {
    if l.horizontal { 0.0 } else { HEADER_H }
}

/// Pointer coordinate along the scrolling direction.
pub fn along(l: &Layout, x: f32, y: f32) -> f32 {
    if l.horizontal { x } else { y }
}

/// Position along the timeline (content coordinates) of a viewer point.
pub fn t_at(l: &Layout, scroll: f32, x: f32, y: f32) -> f32 {
    if l.horizontal { x + scroll } else { y - HEADER_H + scroll }
}

/// Rectangle of the scroll bar thumb, if the content needs scrolling.
pub fn scroll_thumb(l: &Layout, scroll: f32, width: f32, height: f32) -> Option<D2D_RECT_F> {
    let view = viewport_len(l, width, height);
    if l.length <= view + 0.5 {
        return None;
    }
    let track = view - 8.0;
    let size = (track * view / l.length).max(32.0);
    let at = 4.0 + (track - size) * scroll / (l.length - view);
    Some(if l.horizontal {
        let bottom = height - FOOTER_H;
        rect(at, bottom - SCROLLBAR_W + 3.0, at + size, bottom - 3.0)
    } else {
        rect(width - SCROLLBAR_W + 3.0, HEADER_H + at, width - 3.0, HEADER_H + at + size)
    })
}

/// Tells whether a point is on the scroll bar strip.
pub fn on_scrollbar(l: &Layout, x: f32, y: f32, width: f32, height: f32) -> bool {
    let bottom = height - FOOTER_H;
    if l.horizontal { y >= bottom - SCROLLBAR_W && y < bottom } else { x >= width - SCROLLBAR_W && y > HEADER_H && y < bottom }
}

/// Card under the pointer (window coordinates).
pub fn card_at(l: &Layout, scroll: f32, x: f32, y: f32, height: f32) -> Option<usize> {
    let bottom = height - FOOTER_H - if l.horizontal { SCROLLBAR_W } else { 0.0 };
    if y < HEADER_H || y > bottom {
        return None;
    }
    let g = Geo::new(l, scroll);
    let (cx, cy) = (x - g.dx, y - g.dy);
    l.cards.iter().position(|c| cx >= c.x && cx <= c.x + c.w && cy >= c.y && cy <= c.y + c.h)
}

/// Window rectangles of the variation badges (`None` when the step they
/// start at has no card, filtered out for instance).
/// Badges side by side beside one card.
const PER_ROW: usize = 3;

pub fn branch_rects(l: &Layout, scroll: f32, branches: &[Branch]) -> Vec<Option<D2D_RECT_F>> {
    let g = Geo::new(l, scroll);
    let mut on_card: Vec<(usize, usize)> = Vec::new();
    branches
        .iter()
        .map(|b| {
            // The step's card, or the next one of that column shown.
            let ci = l.cards.iter().enumerate().filter(|(_, c)| c.player == b.player && c.event >= b.event).min_by_key(|(_, c)| c.event)?.0;
            let k = on_card.iter().filter(|&&(c, _)| c == ci).count();
            on_card.push((ci, k));
            let total = branches
                .iter()
                .filter(|o| {
                    o.player == b.player
                        && l.cards
                            .iter()
                            .enumerate()
                            .filter(|(_, c)| c.player == o.player && c.event >= o.event)
                            .min_by_key(|(_, c)| c.event)
                            .map(|x| x.0)
                            == Some(ci)
                })
                .count();
            // Up to three badges a row; more rows, centred on the card.
            let (col, row, rows) = (k % PER_ROW, k / PER_ROW, total.div_ceil(PER_ROW));
            let c = &l.cards[ci];
            let pitch = BADGE + 4.0;
            let mut top = c.y + g.dy + (c.h - (rows as f32 * pitch - 4.0)) / 2.0;
            // The line leaves after the step before it: the badges go between
            // that step's card and this one.
            if !l.horizontal
                && let Some(prev) = l.cards.iter().filter(|p| p.player == b.player && p.event < b.event).max_by_key(|p| p.event)
                && prev.y + prev.h <= c.y
            {
                top = (prev.y + prev.h + c.y) / 2.0 + g.dy - (rows as f32 * pitch - 4.0) / 2.0;
            }
            let (x, y) = (c.x + g.dx, top + row as f32 * pitch);
            // Past the step's number.
            let x =
                if c.mirrored { x - 8.0 - STEP_NO_W - (col as f32 + 1.0) * pitch } else { x + c.w + 8.0 + STEP_NO_W + col as f32 * pitch };
            Some(rect(x, y, x + BADGE, y + BADGE))
        })
        .collect()
}

/// Room beside a card for its step number.
const STEP_NO_W: f32 = 30.0;

/// Badge under the pointer (window coordinates).
pub fn branch_at(l: &Layout, scroll: f32, branches: &[Branch], x: f32, y: f32) -> Option<usize> {
    if y < HEADER_H {
        return None;
    }
    branch_rects(l, scroll, branches).iter().position(|r| r.is_some_and(|r| x >= r.left && x <= r.right && y >= r.top && y <= r.bottom))
}

/// Maps content coordinates to the window, for either orientation.
///
/// `t` is the position along the timeline and `c` across it.
#[derive(Clone, Copy)]
struct Geo {
    horizontal: bool,
    dx: f32,
    dy: f32,
}

impl Geo {
    fn new(l: &Layout, scroll: f32) -> Self {
        if l.horizontal {
            Geo { horizontal: true, dx: -scroll, dy: HEADER_H }
        } else {
            Geo { horizontal: false, dx: 0.0, dy: HEADER_H - scroll }
        }
    }

    /// Window point of a (t, c) content position.
    fn pt(&self, t: f32, c: f32) -> (f32, f32) {
        if self.horizontal { (t + self.dx, c + self.dy) } else { (c + self.dx, t + self.dy) }
    }

    fn line(&self, p: &Painter, (t0, c0): (f32, f32), (t1, c1): (f32, f32), color: D2D1_COLOR_F, w: f32) {
        let (a, b) = (self.pt(t0, c0), self.pt(t1, c1));
        p.line(a.0, a.1, b.0, b.1, color, w);
    }

    fn dashed(&self, p: &Painter, (t0, c0): (f32, f32), (t1, c1): (f32, f32), color: D2D1_COLOR_F, w: f32) {
        let (a, b) = (self.pt(t0, c0), self.pt(t1, c1));
        p.dashed(a.0, a.1, b.0, b.1, color, w);
    }
}

/// Visible span of the timeline, in content coordinates, with a margin.
fn visible_span(v: &ViewState, width: f32, height: f32) -> (f32, f32) {
    let len = viewport_len(v.layout, width, height);
    (v.scroll - 200.0, v.scroll + len + 200.0)
}

// --- Painting -----------------------------------------------------------------

/// Draws the viewer, `width` x `height` logical pixels.
pub fn paint(p: &Painter, g: &Gfx, v: &ViewState, width: f32, height: f32) {
    let f = &g.fonts;
    let body_top = HEADER_H;
    let body_bottom = height - FOOTER_H;

    if let Some(doc) = v.doc {
        let l = v.layout;
        let geo = Geo::new(l, v.scroll);
        let clip_bottom = if l.horizontal { body_bottom - SCROLLBAR_W } else { body_bottom };
        p.clip(rect(0.0, body_top, width, clip_bottom));
        let common = l.mode == ViewMode::Common;
        let span = visible_span(v, width, height);
        if common {
            paint_minute_lines(p, v, geo, span);
            paint_axis(p, f, v, geo);
            paint_durations(p, g, doc, v, geo, span);
            paint_connectors(p, doc, v, geo, span);
        }
        paint_cards(p, g, doc, v, geo, span);
        paint_branches(p, g, v);
        paint_drop(p, g, v, geo);
        paint_heads(p, f, doc, v, geo);
        if common {
            paint_time_marks(p, f, v, geo, span);
            paint_moments(p, g, doc, v, geo, span);
            paint_leaves(p, f, doc, v, geo);
        }
        if l.cards.is_empty() {
            let empty = doc.players.iter().all(|pb| pb.events.is_empty());
            let msg = match (empty, v.heading.is_some()) {
                (true, true) => s::tr().bo_empty,
                (true, false) => s::tr().no_orders,
                _ => s::tr().nothing_filtered,
            };
            p.text(msg, &f.small_center, rect(0.0, body_top + 100.0, width, body_top + 130.0), rgba(MUTED, 1.0));
        }
        p.unclip();
        if let Some(t) = scroll_thumb(l, v.scroll, width, height) {
            let strong = v.dragging || v.hover == Hover::Scrollbar;
            p.fill_round(t, 3.0, rgba(if strong { MUTED } else { BORDER }, 1.0));
        }
    }

    paint_header(p, g, v, width);

    // The tooltip goes on top of everything.
    if let (Some(doc), Hover::Card(i)) = (v.doc, v.hover)
        && !v.dragging
        && !v.menu_open
    {
        paint_tooltip(p, g, doc, &v.layout.cards[i], v.mouse, width, height);
    }
    if let Hover::Branch(i) = v.hover
        && !v.menu_open
        && let Some(b) = v.branches.get(i)
    {
        paint_preview(p, g, b, v.mouse, width, height);
    }
}

/// The variation badges: a big number in the variation's colour.
fn paint_branches(p: &Painter, g: &Gfx, v: &ViewState) {
    let f = &g.fonts;
    for (i, (b, r)) in v.branches.iter().zip(branch_rects(v.layout, v.scroll, v.branches)).enumerate() {
        let Some(r) = r else { continue };
        let hovered = v.hover == Hover::Branch(i);
        p.fill_round(r, BADGE / 2.0, rgba(b.color, if hovered { 1.0 } else { 0.85 }));
        p.stroke_round(rect(r.left - 1.5, r.top - 1.5, r.right + 1.5, r.bottom + 1.5), BADGE / 2.0 + 1.5, rgba(BG, 1.0), 1.5);
        centered(p, g, &b.number, &f.title, rect(r.left, r.top - 2.0, r.right, r.bottom), rgba(0xffffff, 1.0));
    }
}

/// Preview of a variation: its name, what is seen and its first steps.
fn paint_preview(p: &Painter, g: &Gfx, b: &Branch, mouse: (f32, f32), width: f32, height: f32) {
    let f = &g.fonts;
    let mut lines: Vec<String> = Vec::new();
    if !b.seen.is_empty() {
        lines.push(format!("{}: {}", s::tr().var_seen, b.seen));
    }
    lines.extend(b.steps.iter().cloned());
    let more = crate::i18n::fill(s::tr().var_more, &[&b.total]);
    let w = lines
        .iter()
        .chain(std::iter::once(&more))
        .map(|l| g.measure(l, &f.small))
        .fold(g.measure(&b.title, &f.bold) + 40.0, f32::max)
        .min(460.0)
        + 28.0;
    let h = 40.0 + lines.len() as f32 * 18.0 + 26.0;
    let mut x = mouse.0 + 16.0;
    let mut y = mouse.1 + 18.0;
    if x + w > width - 8.0 {
        x = mouse.0 - w - 12.0;
    }
    if y + h > height - FOOTER_H - 4.0 {
        y = mouse.1 - h - 10.0;
    }
    let (x, y) = (x.max(8.0), y.max(HEADER_H + 4.0));
    let r = rect(x, y, x + w, y + h);
    p.fill_round(rect(r.left - 2.0, r.top, r.right + 2.0, r.bottom + 6.0), 12.0, rgba(SHADOW, 0.18));
    p.fill_round(r, 10.0, rgba(TOOLTIP, 1.0));
    p.stroke_round(rect(r.left + 0.5, r.top + 0.5, r.right - 0.5, r.bottom - 0.5), 10.0, rgba(b.color, 0.9), 1.0);
    p.fill_round(rect(x + 12.0, y + 12.0, x + 32.0, y + 32.0), 10.0, rgba(b.color, 1.0));
    centered(p, g, &b.number, &f.bold, rect(x + 12.0, y + 12.0, x + 32.0, y + 32.0), rgba(0xffffff, 1.0));
    p.text(&b.title, &f.bold, rect(x + 40.0, y + 10.0, x + w - 12.0, y + 34.0), rgba(TEXT, 1.0));
    let mut ly = y + 40.0;
    for (i, l) in lines.iter().enumerate() {
        let color = if i == 0 && !b.seen.is_empty() { b.color } else { TEXT };
        p.text(l, &f.small, rect(x + 14.0, ly, x + w - 12.0, ly + 18.0), rgba(color, 1.0));
        ly += 18.0;
    }
    p.text(&more, &f.small, rect(x + 14.0, ly + 4.0, x + w - 12.0, ly + 22.0), rgba(FAINT, 1.0));
}

/// Draws a text centred in a box (for formats aligned to the left).
pub fn centered(p: &Painter, g: &Gfx, text: &str, format: &IDWriteTextFormat, r: D2D_RECT_F, color: D2D1_COLOR_F) {
    let w = g.measure(text, format);
    let x = ((r.left + r.right - w) / 2.0).round();
    p.text(text, format, rect(x, r.top, x + w + 2.0, r.bottom), color);
}

/// Header: title, folder, player chips and toolbar.
fn paint_header(p: &Painter, g: &Gfx, v: &ViewState, width: f32) {
    let f = &g.fonts;
    p.fill(rect(0.0, 0.0, width, HEADER_H), rgba(BG, 1.0));
    p.fill(rect(0.0, HEADER_H - 1.0, width, HEADER_H), rgba(BORDER, 1.0));

    let Some(doc) = v.doc else { return };
    // The toolbar sits on a band of its own, under the file's rows.
    p.fill(rect(0.0, BAND_Y, width, HEADER_H - 1.0), rgba(PANEL, 1.0));
    p.fill(rect(0.0, BAND_Y, width, BAND_Y + 1.0), rgba(BORDER, 0.7));
    // Title: map · length · matchup; the folder of the file below it (its
    // name is on the tab).
    let left_of = |f: &dyn Fn(Action) -> bool| v.buttons.iter().filter(|b| f(b.action)).map(|b| b.r.left).fold(width, f32::min);
    let actions_left = left_of(&|a| matches!(a, Action::Save | Action::SaveAs | Action::Print));
    let players_left = left_of(&|a| matches!(a, Action::Player(_) | Action::AddOpponent | Action::CloseVariation));
    let matchup = doc.players.iter().map(|p| p.player.race.letter().to_string()).collect::<Vec<_>>().join("v");
    let title = match v.heading {
        Some(h) => h.to_owned(),
        None => format!("{}   ·   {}   ·   {}", doc.header.map_name, clock(doc.header.frames), matchup),
    };
    p.text(&title, &f.title, rect(layout::PAD, TITLE_Y + 2.0, actions_left - 16.0, TITLE_Y + 30.0), rgba(TEXT, 1.0));
    let location = if v.location.is_empty() { s::tr().not_saved_yet } else { v.location };
    p.text(location, &f.small, rect(layout::PAD, PLAYERS_Y + 4.0, players_left - 16.0, PLAYERS_Y + 22.0), rgba(FAINT, 1.0));

    // Thin separators between the toolbar's groups.
    let mut row: Vec<D2D_RECT_F> = v.buttons.iter().filter(|b| b.r.top >= BAND_Y).map(|b| b.r).collect();
    row.sort_by(|a, b| a.left.total_cmp(&b.left));
    for w in row.windows(2) {
        if w[1].left - w[0].right >= 14.0 {
            let x = ((w[0].right + w[1].left) / 2.0).round() + 0.5;
            p.line(x, TOOLBAR_Y + 5.0, x, TOOLBAR_Y + TOOLBAR_H - 5.0, rgba(BORDER, 1.0), 1.0);
        }
    }

    let shown = v.layout.mode;
    for (i, b) in v.buttons.iter().enumerate() {
        let hovered = v.hover == Hover::Button(i);
        let on = active(b.action, v.options, shown);
        let text = label(b.action, v.options, Some(doc));
        let r = b.r;
        let inset = rect(r.left + 0.5, r.top + 0.5, r.right - 0.5, r.bottom - 0.5);
        match b.action {
            Action::Save => {
                // The main action: filled, brighter while there are changes to save.
                let strong = v.info.dirty || hovered;
                p.fill_round(r, 6.0, rgba(ACCENT, if strong { 0.95 } else { 0.55 }));
                p.text("\u{E74E}", &f.icons, rect(r.left + 10.0, r.top, r.left + 28.0, r.bottom), rgba(BG, 1.0));
                p.text(&text, &f.bold, rect(r.left + 30.0, r.top, r.right - 8.0, r.bottom), rgba(BG, 1.0));
                continue;
            }
            Action::Print => {
                p.fill_round(r, 6.0, rgba(if hovered { CARD_HOVER } else { CARD }, 1.0));
                p.stroke_round(inset, 6.0, rgba(BORDER, 1.0), 1.0);
                p.text("\u{E749}", &f.icons, rect(r.left + 10.0, r.top, r.left + 28.0, r.bottom), rgba(TEXT, 1.0));
                p.text(&text, &f.bold, rect(r.left + 30.0, r.top, r.right - 8.0, r.bottom), rgba(TEXT, 1.0));
                continue;
            }
            Action::SaveAs => {
                p.fill_round(r, 6.0, rgba(if hovered { CARD_HOVER } else { CARD }, 1.0));
                p.stroke_round(inset, 6.0, rgba(if v.info.is_bo { BORDER } else { ACCENT }, if v.info.is_bo { 1.0 } else { 0.8 }), 1.0);
                let text = if v.info.is_bo { text } else { s::tr().btn_save_bo.to_owned() };
                centered(p, g, &text, &f.bold, r, rgba(TEXT, 1.0));
                continue;
            }
            Action::AddOpponent | Action::CloseVariation => {
                p.fill_round(r, 13.0, rgba(if hovered { CARD_HOVER } else { BG }, 1.0));
                p.stroke_round(inset, 13.0, rgba(if hovered { ACCENT } else { BORDER }, 1.0), 1.0);
                centered(p, g, &text, &f.body, r, rgba(if hovered { TEXT } else { MUTED }, 1.0));
                continue;
            }
            _ => {}
        }
        if let Action::Player(pi) = b.action {
            {
                // Player chip: colour dot, name and race; dimmed when hidden.
                let color = pcolor(doc, pi);
                let alpha = if on { 1.0 } else { 0.4 };
                p.fill_round(r, 14.0, rgba(if hovered { CARD_HOVER } else { CARD }, 1.0));
                if on {
                    p.stroke_round(inset, 14.0, rgba(color, 0.7), 1.0);
                }
                p.circle(r.left + 15.0, (r.top + r.bottom) / 2.0, 4.5, rgba(color, alpha));
                // Race and how many steps the view shows of the player.
                let n = v.counts.get(pi).copied().unwrap_or(0);
                // The race as its worker's icon; its name on hover.
                let race = doc.players[pi].player.race;
                let count = format!("({n})");
                let rw = g.measure(&count, &f.small);
                let icon_x = r.right - rw - 26.0;
                let mid = (r.top + r.bottom) / 2.0;
                p.text(&text, &f.bold, rect(r.left + 26.0, r.top, icon_x - 14.0, r.bottom), rgba(TEXT, alpha));
                crate::ui::shell::race_icon(p, g, race, color, (icon_x, mid), 22.0, alpha);
                p.text(&count, &f.small_right, rect(r.right - rw - 12.0, r.top, r.right - 12.0, r.bottom), rgba(MUTED, alpha));
                continue;
            }
        }
        let segmented = matches!(b.action, Action::View(_) | Action::Orientation(_)) || b.compact;
        let zoom = matches!(b.action, Action::ZoomIn | Action::ZoomOut | Action::ZoomReset);
        // The orientation only applies to the common view.
        let dim = matches!(b.action, Action::Orientation(_)) && shown != ViewMode::Common;
        let radius = if segmented || zoom { 6.0 } else { 14.0 };
        let lit = on && !zoom && !dim;
        let bg = if lit { rgba(ACCENT, if hovered { 0.28 } else { 0.18 }) } else { rgba(if hovered { CARD_HOVER } else { CARD }, 1.0) };
        p.fill_round(r, radius, bg);
        if lit {
            p.stroke_round(inset, radius, rgba(ACCENT, 0.5), 1.0);
        }
        let color = rgba(if lit { TEXT } else { MUTED }, if dim { 0.5 } else { 1.0 });
        let room = glyph_room(b.action);
        if room > 0.0 {
            let gx = if b.compact { (r.left + r.right) / 2.0 } else { r.left + 17.0 };
            let gy = (r.top + r.bottom) / 2.0;
            let a = if on { 1.0 } else { 0.55 };
            match b.action {
                Action::Toggle(flt) => glyph(p, filter_category(flt), filter_item(flt), gx, gy, a),
                _ => {
                    // A small duration bar.
                    p.line(gx - 5.0, gy, gx + 6.0, gy, rgba(MUTED, a), 2.5);
                    p.line(gx + 6.0, gy - 3.5, gx + 6.0, gy + 3.5, rgba(MUTED, a), 1.5);
                }
            }
        }
        if b.compact {
            continue;
        }
        if segmented || zoom {
            centered(p, g, &text, &f.body, r, color);
        } else {
            p.text(&text, &f.body, rect(r.left + 12.0 + room, r.top, r.right - 8.0, r.bottom), color);
        }
    }
}

/// Category a filter button stands for, for its legend shape.
fn filter_category(f: Filter) -> Category {
    match f {
        Filter::Workers => Category::Worker,
        Filter::Units => Category::Unit,
        Filter::Buildings => Category::Building,
        _ => Category::Research,
    }
}

/// Item a filter button stands for, for its legend shape.
fn filter_item(f: Filter) -> Item {
    match f {
        Filter::Research => Item::Tech(0),
        _ => Item::Unit(0),
    }
}

/// Small shape that tells the kind of item: ring = worker, dot = unit,
/// square = building, outlined square = technology, chevron = upgrade.
fn glyph(p: &Painter, cat: Category, item: Item, x: f32, y: f32, alpha: f32) {
    let c = rgba(card_color(item, cat), alpha);
    match (cat, item) {
        (Category::Worker, _) => p.ring(x, y, 3.6, c, 1.5),
        (Category::Unit, _) => p.circle(x, y, 4.0, c),
        (Category::Building, _) => p.fill_round(rect(x - 3.8, y - 3.8, x + 3.8, y + 3.8), 1.2, c),
        (_, Item::Tech(_)) => p.stroke_round(rect(x - 3.4, y - 3.4, x + 3.4, y + 3.4), 1.0, c, 1.5),
        _ => {
            p.line(x - 4.2, y + 2.4, x, y - 2.6, c, 1.8);
            p.line(x, y - 2.6, x + 4.2, y + 2.4, c, 1.8);
        }
    }
}

/// Dashed line across the content at every minute.
fn paint_minute_lines(p: &Painter, v: &ViewState, geo: Geo, (lo, hi): (f32, f32)) {
    let l = v.layout;
    let Some(last) = l.knots.last() else { return };
    let end_s = (frame_to_ms(last.0) / 1000) as u32;
    let (c0, c1) = if l.horizontal { (0.0, l.cross) } else { (layout::PAD / 2.0, l.cross - layout::PAD / 2.0) };
    for m in 1..=end_s / 60 {
        let Some(t) = l.t_of_frame(frame_of_second(m * 60)) else { continue };
        if t < lo || t > hi || in_break(l, t) {
            continue;
        }
        geo.dashed(p, (t + ANCHOR, c0), (t + ANCHOR, c1), rgba(BORDER, 0.9), 1.0);
    }
}

/// Tells whether a position falls inside (or right next to) a compressed span.
fn in_break(l: &Layout, t: f32) -> bool {
    l.breaks.iter().any(|b| t > b.t0 - 6.0 && t < b.t1 + 6.0)
}

/// Draws a time mark centred at a window point.
fn pill(p: &Painter, f: &Fonts, (x, y): (f32, f32), text: &str, stroke: D2D1_COLOR_F, fill: D2D1_COLOR_F, ink: D2D1_COLOR_F) {
    let w = if text.len() > 5 { PILL_W + 8.0 } else { PILL_W };
    let r = rect(x - w / 2.0, y - PILL_H / 2.0, x + w / 2.0, y + PILL_H / 2.0);
    p.fill_round(r, PILL_H / 2.0, rgba(BG, 1.0));
    p.fill_round(r, PILL_H / 2.0, fill);
    p.stroke_round(r, PILL_H / 2.0, stroke, 1.0);
    p.text(text, &f.mono_center, r, ink);
}

/// The axis of the common view: the line from the origin to the end, with
/// compressed spans dashed.
fn paint_axis(p: &Painter, f: &Fonts, v: &ViewState, geo: Geo) {
    let l = v.layout;
    let (Some(first), Some(last)) = (l.knots.first(), l.knots.last()) else { return };
    let a = l.axis;
    let line = rgba(BORDER, 1.0);
    let mut at = first.1 + ANCHOR;
    for b in &l.breaks {
        let (b0, b1) = (b.t0 + ANCHOR, b.t1 + ANCHOR);
        if b0 > at {
            geo.line(p, (at, a), (b0, a), line, 2.0);
        }
        geo.dashed(p, (b0, a), (b1, a), rgba(MUTED, 0.8), 2.0);
        if !b.origin {
            let text = format!("+{}:{:02}", b.seconds / 60, b.seconds % 60);
            pill(p, f, geo.pt((b0 + b1) / 2.0, a), &text, rgba(BORDER, 1.0), rgba(BG, 1.0), rgba(FAINT, 1.0));
        }
        at = b1;
    }
    let end = last.1 + ANCHOR;
    if end > at {
        geo.line(p, (at, a), (end, a), line, 2.0);
    }
}

/// Time marks on the axis: the origin, every minute (highlighted) and, when
/// zoomed in, every half minute.
fn paint_time_marks(p: &Painter, f: &Fonts, v: &ViewState, geo: Geo, (lo, hi): (f32, f32)) {
    let l = v.layout;
    let (Some(first), Some(last)) = (l.knots.first(), l.knots.last()) else { return };
    let a = l.axis;
    let minute = (rgba(ACCENT, 0.55), rgba(ACCENT, 0.10), rgba(ACCENT, 1.0));
    let origin = (rgba(ACCENT, 0.9), rgba(ACCENT, 0.22), rgba(TEXT, 1.0));
    let half = (rgba(BORDER, 1.0), rgba(BG, 1.0), rgba(MUTED, 1.0));
    let step = if v.options.zoom >= 2.5 { 30 } else { 60 };
    let spacing = if l.horizontal { PILL_W + 8.0 } else { PILL_H + 6.0 };
    let end_s = (frame_to_ms(last.0) / 1000) as u32;
    let mut prev = first.1;
    let mut sec = step;
    while sec <= end_s {
        if let Some(t) = l.t_of_frame(frame_of_second(sec))
            && t - prev >= spacing
            && !in_break(l, t)
        {
            if t > lo && t < hi {
                let (stroke, fill, ink) = if sec % 60 == 0 { minute } else { half };
                pill(p, f, geo.pt(t + ANCHOR, a), &format!("{}:{:02}", sec / 60, sec % 60), stroke, fill, ink);
            }
            prev = t;
        }
        sec += step;
    }
    // The origin goes last, on top.
    pill(p, f, geo.pt(first.1 + ANCHOR, a), "0:00", origin.0, origin.1, origin.2);
}

/// Index range of the cards whose position along the timeline may be visible.
fn visible_cards(l: &Layout, (lo, hi): (f32, f32)) -> impl Iterator<Item = (usize, &Card)> {
    let extent = if l.horizontal { l.card_w } else { layout::CARD_H };
    l.cards.iter().enumerate().filter(move |(_, c)| {
        let t = l.t_of(c);
        t + extent >= lo && t <= hi
    })
}

/// How long each item takes, next to the axis, in the colour of its kind
/// (green unit, blue building…): a short tick where it is ordered, a dashed
/// line while it is being made and a diamond where it is done. The item
/// under the pointer stands out and gets its completion time.
fn paint_durations(p: &Painter, g: &Gfx, doc: &BuildOrder, v: &ViewState, geo: Geo, (lo, hi): (f32, f32)) {
    let l = v.layout;
    let Some(last) = l.knots.last() else { return };
    let at = |frame: u32| l.t_of_frame(frame).unwrap_or(last.1) + ANCHOR;
    // Time labels of the item under the pointer: (point, text, colour).
    let mut labels: Vec<((f32, f32), String, u32)> = Vec::new();
    let mut hovered_side = Side::Second;
    for (i, c) in l.cards.iter().enumerate() {
        let Some(lane) = c.lane else { continue };
        let pb = &doc.players[c.player];
        let e = &pb.events[c.event];
        let t0 = l.t_of(c) + ANCHOR;
        let done = at(e.done_frame).max(t0 + 4.0);
        // Where the order stopped: cancelled, or no longer there (lost).
        let cut = match e.status {
            Status::Cancelled | Status::Lost => e.end_frame.map(|f| at(f).max(t0 + 4.0)),
            _ => None,
        };
        let t1 = cut.map_or(done, |cut| cut.max(done));
        if t1 < lo || t0 > hi {
            continue;
        }
        let hovered = v.hover == Hover::Card(i);
        let dim = matches!(v.hover, Hover::Card(_)) && !hovered;
        let cat = layout::category(e, data::worker(pb.player.race));
        let color = card_color(e.item, cat);
        let alpha = if hovered {
            1.0
        } else if dim {
            0.35
        } else {
            0.8
        };
        let width = if hovered { 2.0 } else { 1.5 };
        let grey = rgba(FAINT, alpha);
        let cc = l.axis + c.side.sign() * (l.band.lanes_at + lane as f32 * LANE + 3.0);
        geo.line(p, (t0, cc - 2.5), (t0, cc + 2.5), rgba(color, alpha), 1.5);
        let r = if hovered { 5.0 } else { 4.0 };
        match cut {
            // Stopped before it would have finished: coloured up to the cut,
            // then the rest of the planned time in grey, to a hollow diamond.
            Some(cut) if cut < done => {
                geo.dashed(p, (t0, cc), (cut, cc), rgba(color, alpha), width);
                geo.dashed(p, (cut + 4.0, cc), (done - 3.0, cc), grey, 1.0);
                let (dx, dy) = geo.pt(done, cc);
                p.diamond(dx, dy, r, grey);
                p.diamond(dx, dy, r - 1.5, rgba(BG, 1.0));
                cross(p, geo.pt(cut, cc), r, rgba(DANGER, alpha.max(0.6)));
                if hovered {
                    labels.push((geo.pt(cut, cc), format!("✕ {}", clock(e.end_frame.unwrap_or(0))), DANGER));
                    labels.push((geo.pt(done, cc), clock(e.done_frame), FAINT));
                }
            }
            // Lost after it could have finished: the planned duration, then
            // grey up to the moment it was no longer there.
            Some(cut) => {
                geo.dashed(p, (t0, cc), (done - 3.0, cc), rgba(color, alpha), width);
                let (dx, dy) = geo.pt(done, cc);
                p.diamond(dx, dy, r, rgba(color, alpha));
                geo.dashed(p, (done + 4.0, cc), (cut - 4.0, cc), grey, 1.0);
                cross(p, geo.pt(cut, cc), r, rgba(DANGER, alpha.max(0.6)));
                if hovered {
                    labels.push((geo.pt(done, cc), format!("✓ {}", clock(e.done_frame)), color));
                    labels.push((geo.pt(cut, cc), format!("✕ {}", clock(e.end_frame.unwrap_or(0))), DANGER));
                }
            }
            None => {
                geo.dashed(p, (t0, cc), (done - 3.0, cc), rgba(color, alpha), width);
                let (dx, dy) = geo.pt(done, cc);
                p.diamond(dx, dy, r, rgba(color, alpha));
                if hovered {
                    labels.push((geo.pt(done, cc), format!("✓ {}", clock(e.done_frame)), color));
                }
            }
        }
        if hovered {
            hovered_side = c.side;
        }
    }
    // Times of the item under the pointer, beside its marks.
    let f = &g.fonts;
    for ((x, y), text, color) in labels {
        let w = g.measure(&text, &f.mono) + 10.0;
        let r = if l.horizontal {
            // Beside the mark, on the side away from the axis's other lanes.
            let y = if hovered_side == Side::First { y - LABEL_H - 4.0 } else { y + 4.0 };
            rect(x + 6.0, y, x + 6.0 + w, y + LABEL_H)
        } else {
            rect(x - w / 2.0, y + 6.0, x + w / 2.0, y + 6.0 + LABEL_H)
        };
        p.fill_round(r, 4.0, rgba(BG, 1.0));
        p.stroke_round(r, 4.0, rgba(color, 0.8), 1.0);
        p.text(&text, &f.mono_center, r, rgba(color, 1.0));
    }
}

/// An ✕ centred at a window point: where an order was cancelled or lost.
fn cross(p: &Painter, (x, y): (f32, f32), r: f32, color: D2D1_COLOR_F) {
    p.circle(x, y, r + 2.0, rgba(BG, 1.0));
    p.line(x - r * 0.75, y - r * 0.75, x + r * 0.75, y + r * 0.75, color, 1.8);
    p.line(x - r * 0.75, y + r * 0.75, x + r * 0.75, y - r * 0.75, color, 1.8);
}

/// Lines from each card to its moment on the axis.
fn paint_connectors(p: &Painter, doc: &BuildOrder, v: &ViewState, geo: Geo, span: (f32, f32)) {
    let l = v.layout;
    for (i, c) in visible_cards(l, span) {
        let hovered = v.hover == Hover::Card(i);
        let t = l.t_of(c) + ANCHOR;
        // The card's edge that faces the axis.
        let edge = match (l.horizontal, c.side) {
            (false, Side::First) => c.x + c.w,
            (false, _) => c.x,
            (true, Side::First) => c.y + c.h,
            (true, _) => c.y,
        };
        let scout = doc.players[c.player].events[c.event].item == Item::Scout;
        let color = rgba(
            pcolor(doc, c.player),
            if hovered {
                0.9
            } else if scout {
                0.8
            } else {
                0.35
            },
        );
        if scout {
            geo.dashed(p, (t, edge), (t, l.axis), color, 1.5);
        } else {
            geo.line(p, (t, edge), (t, l.axis), color, 1.0);
        }
    }
}

/// Exact moment labels: game time and frame of an order.
struct MomentLabel {
    time: String,
    frame: String,
}

impl MomentLabel {
    fn new(frame: u32) -> Self {
        let (time, frame) = s::exact_time(&clock(frame), frame);
        Self { time, frame }
    }

    /// Width of each part and of the whole, for a character width `cw`.
    fn widths(&self, cw: f32) -> (f32, f32, f32) {
        let tw = self.time.chars().count() as f32 * cw + 2.0;
        let fw = self.frame.chars().count() as f32 * cw + 2.0;
        (tw, fw, tw + cw + fw)
    }
}

/// A dot on the axis for each order, with its exact moment beside it.
fn paint_moments(p: &Painter, g: &Gfx, doc: &BuildOrder, v: &ViewState, geo: Geo, span: (f32, f32)) {
    let l = v.layout;
    let f = &g.fonts;
    let cw = g.measure("0", &f.mono);
    for (i, c) in visible_cards(l, span) {
        let e = &doc.players[c.player].events[c.event];
        let hovered = v.hover == Hover::Card(i);
        let alpha = if e.status == Status::Ok { 1.0 } else { 0.5 };
        let color = pcolor(doc, c.player);
        let t = l.t_of(c) + ANCHOR;
        let (dx, dy) = geo.pt(t, l.axis);
        p.circle(dx, dy, if hovered { 4.5 } else { 3.5 }, rgba(color, alpha));

        let label = MomentLabel::new(e.frame);
        let (tw, fw, total) = label.widths(cw);
        let sign = c.side.sign();
        // Left end and vertical centre of the label, in window coordinates.
        let (x, y) = if l.horizontal {
            let cc = l.axis + sign * (l.band.labels_at + c.row as f32 * LABEL_H + LABEL_H / 2.0);
            let (px, py) = geo.pt(t, cc);
            (px + 4.0, py)
        } else {
            let near = l.axis + sign * (l.band.labels_at + 2.0);
            let (px, py) = geo.pt(t, near);
            (if c.side == Side::First { px - total } else { px }, py)
        };
        let (top, bottom) = (y - LABEL_H / 2.0, y + LABEL_H / 2.0);
        p.fill_round(rect(x - 3.0, top + 1.0, x + total + 3.0, bottom - 1.0), 4.0, rgba(BG, 1.0));
        p.text(&label.time, &f.mono, rect(x, top, x + tw, bottom), rgba(color, alpha));
        p.text(&label.frame, &f.mono, rect(x + total - fw, top, x + total, bottom), rgba(if hovered { MUTED } else { FAINT }, alpha));
    }
}

/// Marks the moment each player left the game, if it falls on the axis.
fn paint_leaves(p: &Painter, f: &Fonts, doc: &BuildOrder, v: &ViewState, geo: Geo) {
    let l = v.layout;
    for (k, h) in l.heads.iter().enumerate() {
        let pb = &doc.players[h.player];
        let Some(lf) = pb.left_frame else { continue };
        let Some(t) = l.t_of_frame(lf) else { continue };
        let side = if l.heads.len() == 2 && k == 0 { Side::First } else { Side::Second };
        let sign = side.sign();
        let t = t + ANCHOR;
        let c0 = l.axis + sign * l.band.half;
        let c1 = c0 + sign * 100.0;
        let color = pcolor(doc, h.player);
        geo.line(p, (t, c0), (t, c1), rgba(color, 0.7), 1.0);
        let (x, y) = geo.pt(t, c1);
        let text = s::player_left(&clock(lf));
        let (r, fmt) = if l.horizontal {
            (rect(x + 4.0, y - 10.0, x + 160.0, y + 10.0), &f.small)
        } else if side == Side::First {
            (rect(x - 160.0, y - 10.0, x - 6.0, y + 10.0), &f.small_right)
        } else {
            (rect(x + 6.0, y - 10.0, x + 160.0, y + 10.0), &f.small)
        };
        p.text(&text, fmt, r, rgba(color, 0.95));
    }
}

/// Player names next to their cards.
fn paint_heads(p: &Painter, f: &Fonts, doc: &BuildOrder, v: &ViewState, geo: Geo) {
    for h in &v.layout.heads {
        let pb = &doc.players[h.player];
        let color = pcolor(doc, h.player);
        let n = v.counts.get(h.player).copied().unwrap_or(0);
        let text = format!("{}  ·  ({n})", pb.player.name);
        // In the horizontal timeline the names stay at the left edge while scrolling.
        let (x, y) = if v.layout.horizontal { (h.x, h.y + geo.dy) } else { (h.x + geo.dx, h.y + geo.dy) };
        let fmt = if h.align_right { &f.bold_right } else { &f.bold };
        p.text(&text, fmt, rect(x + 2.0, y, x + h.w - 2.0, y + 22.0), rgba(color, 1.0));
    }
}

/// Where a dragged step would go: a line across its side of the timeline,
/// with the time, red when the tech tree does not allow it.
fn paint_drop(p: &Painter, g: &Gfx, v: &ViewState, geo: Geo) {
    let (Some(d), l) = (v.drop, v.layout) else { return };
    let Some(c) = l.cards.iter().find(|c| c.player == 0 && c.event == d.event) else { return };
    let color = if d.blocked.is_some() { DANGER } else { ACCENT };
    // Across the dragged card's lane: from the axis to the card's far edge.
    let (near, far) = if l.horizontal { (c.y, c.y + c.h) } else { (c.x, c.x + c.w) };
    let (c0, c1) = if l.mode == ViewMode::Common { (l.axis.min(near), l.axis.max(far)) } else { (near, far) };
    geo.line(p, (d.t, c0), (d.t, c1), rgba(color, 0.95), 2.0);
    let (x, y) = geo.pt(d.t, c1);
    let text = match &d.blocked {
        Some(why) => format!("{}  ·  {why}", clock(d.frame)),
        None => clock(d.frame),
    };
    let f = &g.fonts;
    let w = g.measure(&text, &f.small) + 14.0;
    let r = if l.horizontal {
        rect(x - w / 2.0, y + 4.0, x + w / 2.0, y + 4.0 + LABEL_H + 2.0)
    } else {
        rect(x - w, y - LABEL_H - 6.0, x, y - 4.0)
    };
    p.fill_round(r, 4.0, rgba(BG, 1.0));
    p.stroke_round(r, 4.0, rgba(color, 0.9), 1.0);
    p.text(&text, &f.small_center, r, rgba(color, 1.0));
}

/// Visible cards.
fn paint_cards(p: &Painter, g: &Gfx, doc: &BuildOrder, v: &ViewState, geo: Geo, span: (f32, f32)) {
    // Step numbers count the cards shown: with workers hidden there are
    // fewer steps, and the numbers follow.
    let mut numbers: Vec<Vec<(usize, usize)>> = vec![Vec::new(); doc.players.len()];
    for c in &v.layout.cards {
        if let Some(n) = numbers.get_mut(c.player) {
            n.push((c.event, 0));
        }
    }
    for n in numbers.iter_mut() {
        n.sort_unstable();
        n.dedup_by_key(|x| x.0);
        for (k, x) in n.iter_mut().enumerate() {
            x.1 = k + 1;
        }
    }
    for (i, c) in visible_cards(v.layout, span) {
        let pb = &doc.players[c.player];
        let e = &pb.events[c.event];
        let cat = layout::category(e, data::worker(pb.player.race));
        let hovered = v.hover == Hover::Card(i);
        let n = v.ordinals.get(c.player).and_then(|o| o.get(c.event)).copied().unwrap_or(0);
        let (x, y) = (c.x + geo.dx, c.y + geo.dy);
        if cat == Category::Scout {
            paint_scout(p, g, (e, n), c, (x, y), (pcolor(doc, c.player), hovered), data::worker(pb.player.race));
        } else {
            paint_card(p, g, (e, cat, n), c, (x, y), (pcolor(doc, c.player), hovered));
        }
        // A variation: the steps it shares with its line are faded, its own
        // steps stand out.
        if pb.shared > 0 && cat != Category::Scout {
            let r = rect(x, y, x + c.w, y + c.h);
            if c.event < pb.shared {
                if !hovered {
                    p.fill_round(r, 8.0, rgba(BG, 0.5));
                }
            } else {
                p.stroke_round(rect(x - 1.0, y - 1.0, x + c.w + 1.0, y + c.h + 1.0), 9.0, rgba(pcolor(doc, c.player), 0.95), 2.0);
            }
        }
        // The step's number, small and plain, outside the card on the side
        // away from the axis (the variation numbers are coloured discs, the
        // counts sit on the icons).
        if let Some(&(_, step)) = numbers.get(c.player).and_then(|n| n.binary_search_by_key(&c.event, |x| x.0).ok().map(|k| &n[k])) {
            let text = format!("#{step}");
            let w = g.measure(&text, &g.fonts.badge) + 4.0;
            let bx = if c.mirrored { x - 6.0 - w } else { x + c.w + 6.0 };
            let mid = y + c.h / 2.0;
            p.text(&text, &g.fonts.badge, rect(bx, mid - 7.0, bx + w, mid + 7.0), rgba(FAINT, 1.0));
        }
        if v.drop.is_some_and(|d| c.player == 0 && d.event == c.event) {
            // The step being dragged fades where it was.
            p.fill_round(rect(x, y, x + c.w, y + c.h), 8.0, rgba(BG, 0.55));
        }
        if v.selected == Some((c.player, c.event)) {
            p.stroke_round(rect(x - 2.5, y - 2.5, x + c.w + 2.5, y + c.h + 2.5), 10.0, rgba(ACCENT, 1.0), 2.0);
        }
        if v.options.queues {
            paint_marks(p, g, doc, v, c, (x, y));
        }
    }
    paint_variation_start(p, g, doc, v.layout, geo);
}

/// Where a variation's own steps begin: a line from the axis to its first
/// own card, with the variation's full name.
fn paint_variation_start(p: &Painter, g: &Gfx, doc: &BuildOrder, l: &Layout, geo: Geo) {
    for (pi, pb) in doc.players.iter().enumerate() {
        if pb.shared == 0 || pb.reference {
            continue;
        }
        let Some(c) = l.cards.iter().filter(|c| c.player == pi && c.event >= pb.shared).min_by_key(|c| c.event) else { continue };
        let ink = rgba(pcolor(doc, pi), 1.0);
        let text = crate::i18n::fill(s::tr().var_starts, &[&pb.player.name]);
        let f = &g.fonts;
        let w = g.measure(&text, &f.small) + 16.0;
        if l.horizontal {
            let x = c.x + geo.dx - 6.0;
            let (y0, y1) = (l.axis + geo.dy, c.y + geo.dy + c.h + 8.0);
            p.line(x, y0, x, y1, ink, 2.0);
            let r = rect(x - w / 2.0, y1, x + w / 2.0, y1 + 20.0);
            p.fill_round(r, 10.0, rgba(BG, 0.95));
            p.stroke_round(r, 10.0, ink, 1.5);
            centered(p, g, &text, &f.small, r, ink);
        } else {
            let y = c.y + geo.dy - 4.0;
            let (x0, x1) = (l.axis + geo.dx, c.x + geo.dx + c.w + 12.0);
            p.line(x0, y, x1, y, ink, 2.0);
            p.circle(x0, y, 4.0, ink);
            let r = rect(x1, y - 10.0, x1 + w, y + 10.0);
            p.fill_round(r, 10.0, rgba(BG, 0.95));
            p.stroke_round(r, 10.0, ink, 1.5);
            centered(p, g, &text, &f.small, r, ink);
        }
    }
}

/// Small marks beside a step, on its outer side: the click of a building
/// (the worker walked there first) and the units that entered the
/// producer's queue while this one was being made.
fn paint_marks(p: &Painter, g: &Gfx, doc: &BuildOrder, v: &ViewState, c: &Card, (x, y): (f32, f32)) {
    let pb = &doc.players[c.player];
    let e = &pb.events[c.event];
    let mut marks: Vec<String> = Vec::new();
    if e.source == Source::Build && e.order_frame < e.frame {
        marks.push(s::mark_click(&clock(e.order_frame), e.order_frame));
    }
    if e.slot > 0 && e.status == Status::Ok {
        for (k, q) in pb.events.iter().enumerate() {
            if q.slot == e.slot
                && q.status == Status::Ok
                && q.order_frame >= e.frame
                && q.order_frame < e.done_frame
                && q.order_frame + 1 < q.frame
            {
                let n = v.ordinals.get(c.player).and_then(|o| o.get(k)).copied().unwrap_or(0);
                marks.push(s::mark_queued(n, q.name(), &clock(q.order_frame)));
            }
        }
    }
    if marks.is_empty() {
        return;
    }
    let f = &g.fonts;
    let text = marks.join("  ·  ");
    let w = g.measure(&text, &f.small) + 12.0;
    let mid = y + c.h / 2.0;
    let r = if c.mirrored {
        rect(x - w - 6.0 - STEP_NO_W, mid - 9.0, x - 6.0 - STEP_NO_W, mid + 9.0)
    } else {
        rect(x + c.w + 6.0 + STEP_NO_W, mid - 9.0, x + c.w + 6.0 + STEP_NO_W + w, mid + 9.0)
    };
    p.fill_round(r, 9.0, rgba(BG, 0.9));
    p.stroke_round(r, 9.0, rgba(BORDER, 1.0), 1.0);
    centered(p, g, &text, &f.small, r, rgba(MUTED, 1.0));
}

/// The command icons' yellow on the game's console.
pub const RESEARCH_YELLOW: u32 = 0xfcfc38;

/// A research or upgrade icon as the game shows it: yellow, inside its button.
pub fn research_icon(p: &Painter, item: Item, r: D2D_RECT_F, alpha: f32) -> bool {
    let k = (r.right - r.left) * 0.12;
    p.icon_tinted(item, rect(r.left + k, r.top + k, r.right - k, r.bottom - k), RESEARCH_YELLOW, alpha)
}

/// An item's picture: a unit's or building's sprite in a player's colour,
/// research in the console's yellow, the command icon otherwise.
pub fn item_image(p: &Painter, item: Item, r: D2D_RECT_F, color: u32, alpha: f32) -> bool {
    match item {
        Item::Tech(_) | Item::Upgrade(_) => research_icon(p, item, r, alpha),
        _ => p.sprite(item, r, color, alpha) || p.icon(item, r, alpha),
    }
}

/// One card: background, player outline and stripe, icon with its number,
/// kind shape, name and detail line.
fn paint_card(p: &Painter, g: &Gfx, (e, cat, n): (&Event, Category, u16), c: &Card, (x, y): (f32, f32), (color, hovered): (u32, bool)) {
    let f = &g.fonts;
    let r = rect(x, y, x + c.w, y + c.h);
    let ok = e.status == Status::Ok;
    let ghost = layout::failed(e.status);
    // A lost item was built, so it is dimmed less than a cancelled order; a
    // failed attempt is only a ghost of a card.
    let alpha = match e.status {
        Status::Ok => 1.0,
        Status::Lost => 0.6,
        _ if ghost => 0.45,
        _ => 0.5,
    };
    if ghost {
        // No fill, a dashed outline: an order that never happened.
        if hovered {
            p.fill_round(r, 8.0, rgba(CARD, 0.6));
        }
        dashed_round(
            p,
            rect(r.left + 0.5, r.top + 0.5, r.right - 0.5, r.bottom - 0.5),
            8.0,
            rgba(DANGER, if hovered { 0.9 } else { 0.55 }),
        );
    } else {
        p.fill_round(r, 8.0, rgba(if hovered { CARD_HOVER } else { CARD }, 1.0));
        p.stroke_round(
            rect(r.left + 0.5, r.top + 0.5, r.right - 0.5, r.bottom - 0.5),
            8.0,
            rgba(color, if hovered { 0.9 } else { 0.3 * alpha }),
            1.0,
        );
    }
    // Cards left of the axis are mirrored, so the icon sits next to it.
    let (stripe, icon_x, glyph_x) =
        if c.mirrored { (x + c.w - 4.0, x + c.w - 44.0, x + 11.0) } else { (x + 1.0, x + 12.0, x + c.w - 11.0) };
    if !ghost {
        p.fill_round(
            rect(stripe, y + 9.0, stripe + 3.0, y + c.h - 9.0),
            1.5,
            rgba(
                if ok {
                    color
                } else if e.status == Status::Lost {
                    FAINT
                } else {
                    DANGER
                },
                alpha,
            ),
        );
    }
    let icon_r = rect(icon_x, y + 6.0, icon_x + ICON_DRAW, y + 6.0 + ICON_DRAW);
    // An upgrade's badge is its level, always shown (not a count).
    let n = if matches!(e.item, Item::Upgrade(_)) && e.level > 0 { e.level as u16 } else { n };
    // The game's sprite in the player's colour; research keeps its command
    // icon, in the console's yellow and a little smaller, as in the game.
    if !item_image(p, e.item, icon_r, color, alpha) {
        // No icon: a tinted placeholder square.
        p.fill_round(rect(icon_x + 4.0, y + 10.0, icon_x + 28.0, y + 34.0), 6.0, rgba(card_color(e.item, cat), 0.25 * alpha));
    }
    if n > 0 {
        // The number sits on the icon's corner that faces the card's text.
        let text = n.to_string();
        let w = (g.measure(&text, &f.badge) + 7.0).max(15.0);
        let bx = if c.mirrored { icon_x - 3.0 } else { icon_x + ICON_DRAW + 3.0 - w };
        let b = rect(bx, y + 25.0, bx + w, y + 39.0);
        p.fill_round(b, 7.0, rgba(BG, 0.92 * alpha));
        p.stroke_round(b, 7.0, rgba(card_color(e.item, cat), 0.9 * alpha), 1.0);
        p.text(&text, &f.badge, b, rgba(TEXT, alpha));
    }
    if c.repeats > 1 {
        // Identical attempts in a row: one card, with how many.
        let text = s::repeats(c.repeats as usize);
        let w = g.measure(&text, &f.badge) + 10.0;
        let bx = if c.mirrored { x + 4.0 } else { x + c.w - 4.0 - w };
        let b = rect(bx, y + 5.0, bx + w, y + 19.0);
        p.fill_round(b, 7.0, rgba(DANGER, 0.18));
        p.text(&text, &f.badge, b, rgba(DANGER, 0.95));
    } else {
        glyph(p, cat, e.item, glyph_x, y + 12.0, 0.9 * alpha);
    }
    let t = card_text(f, e, c);
    p.text(&t.name, t.name_format, rect(x + t.x0, y + NAME_Y.0, x + t.x1, y + NAME_Y.1), rgba(TEXT, alpha));
    p.text(&t.detail, t.detail_format, rect(x + t.x0, y + DETAIL_Y.0, x + t.x1, y + DETAIL_Y.1), rgba(MUTED, alpha));
}

/// A scouting step: no card. In the card's place, on the side that faces
/// the axis, the worker in a dashed ring and a dashed pill with the moment.
fn paint_scout(p: &Painter, g: &Gfx, (e, n): (&Event, u16), c: &Card, (x, y): (f32, f32), (color, hovered): (u32, bool), worker: u16) {
    let f = &g.fonts;
    let mid = y + c.h / 2.0;
    let rx = if c.mirrored { x + c.w - 18.0 } else { x + 18.0 };
    let ink = rgba(color, if hovered { 1.0 } else { 0.9 });
    p.circle(rx, mid, 16.0, rgba(BG, 1.0));
    p.dashed_ring(rx, mid, 16.0, ink, 1.5);
    let wr = rect(rx - 12.0, mid - 12.0, rx + 12.0, mid + 12.0);
    if !p.sprite(Item::Unit(worker), wr, color, 1.0) {
        p.icon(Item::Unit(worker), wr, 1.0);
    }
    if n > 0 {
        // Its number, on the ring: the first scout, the second.
        let text = n.to_string();
        let w = (g.measure(&text, &f.badge) + 7.0).max(15.0);
        let b = rect(rx + 6.0, mid + 4.0, rx + 6.0 + w, mid + 18.0);
        p.fill_round(b, 7.0, rgba(BG, 0.95));
        p.stroke_round(b, 7.0, ink, 1.0);
        p.text(&text, &f.badge, b, rgba(TEXT, 1.0));
    }
    let text = format!("{}  ·  {} ({})", s::tr().scout_step, clock(e.frame), e.frame);
    let w = (g.measure(&text, &f.small) + 18.0).min(c.w - 40.0);
    let r = if c.mirrored {
        rect(rx - 22.0 - w, mid - 11.0, rx - 22.0, mid + 11.0)
    } else {
        rect(rx + 22.0, mid - 11.0, rx + 22.0 + w, mid + 11.0)
    };
    p.fill_round(r, 11.0, rgba(if hovered { CARD_HOVER } else { BG }, 1.0));
    dashed_round(p, r, 11.0, ink);
    centered(p, g, &text, &f.small, r, ink);
}

/// A card outline drawn with dashes: dashed sides, cut corners.
fn dashed_round(p: &Painter, r: D2D_RECT_F, k: f32, color: D2D1_COLOR_F) {
    let c = k * 0.6;
    p.dashed(r.left + c, r.top, r.right - c, r.top, color, 1.0);
    p.dashed(r.left + c, r.bottom, r.right - c, r.bottom, color, 1.0);
    p.dashed(r.left, r.top + c, r.left, r.bottom - c, color, 1.0);
    p.dashed(r.right, r.top + c, r.right, r.bottom - c, color, 1.0);
    p.line(r.left, r.top + c, r.left + c, r.top, color, 1.0);
    p.line(r.right - c, r.top, r.right, r.top + c, color, 1.0);
    p.line(r.left, r.bottom - c, r.left + c, r.bottom, color, 1.0);
    p.line(r.right - c, r.bottom, r.right, r.bottom - c, color, 1.0);
}

/// Room before and after the texts of a card: stripe and icon on one side,
/// the kind shape on the other.
const CARD_TEXT_START: f32 = 52.0;
const CARD_TEXT_END: f32 = 24.0;

/// Second line of a card: time and supply, or that the order was cancelled.
fn card_detail(e: &Event) -> String {
    let time = clock(e.frame);
    let t = s::tr();
    match (e.status, e.end_frame) {
        (Status::Ok, _) => s::card_detail(&time, e.supply(), e.supply_cap()),
        (Status::Lost, Some(gone)) => s::card_lost(&time, &clock(gone)),
        (Status::Rejected, _) => s::card_failed(&time, t.reason_rejected),
        (Status::SupplyBlocked, _) => s::card_failed(&time, t.reason_blocked),
        (Status::NoResources, _) => s::card_failed(&time, t.reason_no_resources),
        (Status::Impossible, _) => s::card_failed(&time, t.reason_impossible),
        _ => s::card_cancelled(&time),
    }
}

/// Width every card of the replay needs for its texts, with the current
/// filters: the widest name or detail line, plus the icon and the margins.
pub fn card_width(g: &Gfx, doc: &BuildOrder, o: &Options) -> f32 {
    let f = &g.fonts;
    let mut widest: f32 = 0.0;
    for pb in &doc.players {
        let worker = data::worker(pb.player.race);
        for e in pb.events.iter().filter(|e| o.shows(e, worker)) {
            // An upgrade's level goes on its badge, not in its name.
            let name = e.name().to_owned();
            widest = widest.max(g.measure(&name, &f.bold)).max(g.measure(&card_detail(e), &f.small));
        }
    }
    (widest + CARD_TEXT_START + CARD_TEXT_END + 4.0).ceil()
}

/// Vertical bands of the two text lines inside a card.
const NAME_Y: (f32, f32) = (5.0, 24.0);
const DETAIL_Y: (f32, f32) = (23.0, 40.0);

/// Texts of a card and the horizontal band they occupy, relative to the card.
struct CardText<'f> {
    name: String,
    detail: String,
    name_format: &'f IDWriteTextFormat,
    detail_format: &'f IDWriteTextFormat,
    x0: f32,
    x1: f32,
}

/// Builds the texts of a card. Shared by painting and prewarming, so both
/// produce identical cache keys.
fn card_text<'f>(f: &'f Fonts, e: &Event, c: &Card) -> CardText<'f> {
    // An upgrade's level goes on its badge, not in its name.
    let name = e.name().to_owned();
    let detail = card_detail(e);
    let (x0, x1) = if c.mirrored { (CARD_TEXT_END, c.w - CARD_TEXT_START) } else { (CARD_TEXT_START, c.w - CARD_TEXT_END) };
    let (name_format, detail_format) = if c.mirrored { (&f.bold_right, &f.small_right) } else { (&f.bold, &f.small) };
    CardText { name, detail, name_format, detail_format, x0, x1 }
}

/// Lays out the texts of the cards and their time labels in advance.
///
/// This runs when a replay opens or the filters, zoom or size change, so no
/// frame has to do it while scrolling and new cards never cause a stutter.
/// `range` limits the cards by position along the timeline (`None` = all).
pub fn prewarm(g: &Gfx, doc: &BuildOrder, l: &Layout, range: Option<(f32, f32)>) {
    let cw = g.measure("0", &g.fonts.mono);
    for c in &l.cards {
        let t = l.t_of(c);
        if let Some((t0, t1)) = range
            && (t + l.card_w < t0 || t > t1)
        {
            continue;
        }
        let e = &doc.players[c.player].events[c.event];
        let text = card_text(&g.fonts, e, c);
        g.prewarm(&text.name, text.name_format, text.x1 - text.x0, NAME_Y.1 - NAME_Y.0);
        g.prewarm(&text.detail, text.detail_format, text.x1 - text.x0, DETAIL_Y.1 - DETAIL_Y.0);
        if l.mode == ViewMode::Common {
            let label = MomentLabel::new(e.frame);
            let (tw, fw, _) = label.widths(cw);
            g.prewarm(&label.time, &g.fonts.mono, tw, LABEL_H);
            g.prewarm(&label.frame, &g.fonts.mono, fw, LABEL_H);
        }
    }
}

/// Detail panel of the card under the pointer.
fn paint_tooltip(p: &Painter, g: &Gfx, doc: &BuildOrder, c: &Card, mouse: (f32, f32), width: f32, height: f32) {
    let f = &g.fonts;
    let pb = &doc.players[c.player];
    let e = &pb.events[c.event];
    let name = if e.level > 0 { s::upgrade_level(e.name(), e.level) } else { s::item_label(e.item, 0) };

    let mut lines: Vec<(&str, String)> = Vec::new();
    lines.push((s::tr().tip_order, s::order_time(&clock(e.frame), e.frame)));
    let carried_out = matches!(e.status, Status::Ok | Status::Lost | Status::Cancelled);
    if carried_out && e.done_frame > e.frame {
        // The production time, as the Steps tab gives it: without the
        // animation at its end.
        let finish = match e.item {
            Item::Unit(id) | Item::Building(id) => replay::data::finish(id).frames(),
            _ => 0,
        };
        let frames = (e.done_frame - e.frame).saturating_sub(finish);
        lines.push((s::tr().tip_duration, format!("{:.1} s ({frames})", frames as f64 * 0.042)));
        // Stopped before finishing: the planned end, said as such.
        let stopped = e.status == Status::Cancelled || (e.status == Status::Lost && e.end_frame.is_some_and(|f| f < e.done_frame));
        let key = if stopped { s::tr().tip_would_finish } else { s::tr().tip_done };
        lines.push((key, s::done_time(&s::order_time(&clock(e.done_frame), e.done_frame))));
    }
    lines.push((s::tr().tip_supply, format!("{} / {}", e.supply(), e.supply_cap())));
    if let Item::Unit(id) | Item::Building(id) = e.item
        && let Some(d) = data::unit(id)
    {
        lines.push((s::tr().tip_cost, s::cost(d.minerals, d.gas)));
    }
    let research = match e.item {
        Item::Tech(id) => data::tech(id),
        Item::Upgrade(id) => data::upgrade(id),
        _ => None,
    };
    if let Some(d) = research {
        let (m, g) = if matches!(e.item, Item::Upgrade(_)) { (d.cost_at(e.level), d.gas_at(e.level)) } else { (d.cost, d.cost) };
        lines.push((s::tr().tip_cost, s::cost(m, g)));
    }
    lines.push((s::tr().tip_source, s::source(e.source).into()));
    match (e.status, e.end_frame) {
        (Status::Cancelled, Some(f)) => lines.push((s::tr().tip_status, s::tip_cancelled_at(&s::order_time(&clock(f), f)))),
        (Status::Cancelled, None) => lines.push((s::tr().tip_status, s::tr().tip_cancelled.into())),
        (Status::Lost, Some(f)) => lines.push((s::tr().tip_status, s::tip_lost(&clock(f)))),
        (Status::Rejected, _) => lines.push((s::tr().tip_status, s::tr().status_rejected.into())),
        (Status::SupplyBlocked, _) => lines.push((s::tr().tip_status, s::tr().status_blocked.into())),
        (Status::NoResources, _) => lines.push((s::tr().tip_status, s::tr().status_no_resources.into())),
        (Status::Impossible, _) => lines.push((s::tr().tip_status, s::tr().status_impossible.into())),
        _ => {}
    }
    if e.order_frame < e.frame {
        lines.push((s::tr().tip_ordered, clock(e.order_frame)));
    }
    if c.repeats > 1 {
        lines.push(("", s::repeats(c.repeats as usize)));
    }
    lines.push((s::tr().tip_player, pb.player.name.clone()));
    // The author's note, last.
    if !e.note.trim().is_empty() {
        lines.push((s::tr().editor_note, e.note.trim().to_owned()));
    }

    // Size and position: next to the pointer, flipped to stay inside the window.
    let key_w = lines.iter().map(|(k, _)| g.measure(k, &f.small)).fold(0.0, f32::max);
    let val_w = lines.iter().map(|(_, v)| g.measure(v, &f.small)).fold(0.0, f32::max);
    let w = (key_w + val_w + 44.0).max(g.measure(&name, &f.bold) + 28.0).min(400.0);
    let h = 38.0 + lines.len() as f32 * 18.0 + 6.0;
    let mut x = mouse.0 + 16.0;
    let mut y = mouse.1 + 18.0;
    if x + w > width - 8.0 {
        x = mouse.0 - w - 12.0;
    }
    if y + h > height - FOOTER_H - 4.0 {
        y = mouse.1 - h - 10.0;
    }
    let x = x.max(8.0);
    let y = y.max(HEADER_H + 4.0);
    let r = rect(x, y, x + w, y + h);

    // Soft shadow (two translucent layers), then the panel.
    p.fill_round(rect(r.left - 2.0, r.top, r.right + 2.0, r.bottom + 6.0), 12.0, rgba(SHADOW, 0.18));
    p.fill_round(rect(r.left - 1.0, r.top, r.right + 1.0, r.bottom + 3.0), 11.0, rgba(SHADOW, 0.22));
    p.fill_round(r, 10.0, rgba(TOOLTIP, 1.0));
    p.stroke_round(rect(r.left + 0.5, r.top + 0.5, r.right - 0.5, r.bottom - 0.5), 10.0, rgba(BORDER, 1.0), 1.0);
    let cat = layout::category(e, data::worker(pb.player.race));
    p.fill_round(rect(x + 14.0, y + 14.0, x + 17.0, y + 30.0), 1.5, rgba(pcolor(doc, c.player), 1.0));
    glyph(p, cat, e.item, x + w - 18.0, y + 22.0, 1.0);
    p.text(&name, &f.bold, rect(x + 24.0, y + 10.0, x + w - 30.0, y + 34.0), rgba(TEXT, 1.0));
    let mut ly = y + 38.0;
    for (k, val) in &lines {
        p.text(k, &f.small, rect(x + 14.0, ly, x + 14.0 + key_w, ly + 18.0), rgba(FAINT, 1.0));
        p.text(val, &f.small, rect(x + 28.0 + key_w, ly, x + w - 12.0, ly + 18.0), rgba(TEXT, 1.0));
        ly += 18.0;
    }
}
