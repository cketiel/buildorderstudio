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
//!
//! | Module | Purpose |
//! | --- | --- |
//! | `toolbar` | The toolbar's buttons and how they group |
//! | `header` | Title, players and the toolbar's drawing |
//! | `timeline` | Axis, minute marks, durations, connectors and moments |
//! | `cards` | The cards of the orders and the tooltip |

mod cards;
mod header;
mod timeline;
mod toolbar;
pub(crate) use cards::{card_width, item_image, prewarm};
use cards::{paint_cards, paint_tooltip};
use header::paint_header;
pub(crate) use timeline::paint_moment;
use timeline::{
    paint_axis, paint_branches, paint_connectors, paint_drop, paint_durations, paint_heads, paint_leaves, paint_minute_lines,
    paint_moments, paint_preview, paint_time_marks,
};
pub(crate) use toolbar::toolbar;

use replay::build_order::{BuildOrder, MS_PER_FRAME, frame_to_ms};
use replay::header::Race;
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_COLOR_F};
use windows::Win32::Graphics::DirectWrite::IDWriteTextFormat;

use crate::platform::gfx::{Gfx, Painter, rect, rgba};
use crate::strings as s;
pub(crate) use crate::ui::layout::SCROLLBAR_W;
use crate::ui::layout::{Layout, Options, Orientation, ViewMode};
use crate::ui::menu::Menu;
use crate::ui::theme::{BORDER, GAME_COLORS, MUTED, player_color};

/// Height of the viewer header: the title and the file's actions, the
/// folder and the players, and the toolbar on a band of its own.
pub(crate) const HEADER_H: f32 = 114.0;
/// Room left at the bottom of the viewer (the status bar belongs to the window).
pub(crate) const FOOTER_H: f32 = 0.0;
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
pub(crate) fn clock(frame: u32) -> String {
    let s = frame_to_ms(frame) / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

/// First frame at or after a game time in seconds.
fn frame_of_second(s: u32) -> u32 {
    (s * 1000).div_ceil(MS_PER_FRAME)
}

/// A player as the window shows it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PlayerLabel {
    /// Name, as in the replay.
    pub name: String,
    /// Race.
    pub race: Race,
    /// Colour, as [`pcolor`] gives it.
    pub color: u32,
}

impl PlayerLabel {
    /// The player `i` of a build order.
    pub(crate) fn of(doc: &BuildOrder, i: usize) -> Self {
        let p = &doc.players[i].player;
        Self { name: p.name.clone(), race: p.race, color: pcolor(doc, i) }
    }
}

/// Colour of a player. Two players with the same in-game colour (possible in
/// custom games) still get different ones.
pub(crate) fn pcolor(doc: &BuildOrder, i: usize) -> u32 {
    const ALT: [u32; 4] = [GAME_COLORS[4], GAME_COLORS[2], GAME_COLORS[3], GAME_COLORS[7]];
    let base = |j: usize| player_color(doc.players[j].player.color);
    let same = (0..i).filter(|&j| base(j) == base(i)).count();
    if same == 0 { base(i) } else { ALT[(i + same) % ALT.len()] }
}

/// A player's colour a third of the way to white: the game's dark blue and brown are lost on dark ground.
pub(crate) fn lighter(color: u32) -> u32 {
    let channel = |shift: u32| {
        let c = (color >> shift) & 0xff;
        (c + (0xff - c) / 3) << shift
    };
    channel(16) | channel(8) | channel(0)
}

// --- Toolbar ------------------------------------------------------------------

/// Card categories the user can toggle.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Filter {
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
pub(crate) enum Action {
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
pub(crate) struct FileInfo {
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
pub(crate) struct Branch {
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

/// Size of a badge.
const BADGE: f32 = 26.0;

/// A positioned header button.
#[derive(Clone, Copy)]
pub(crate) struct Button {
    pub r: D2D_RECT_F,
    pub action: Action,
    /// Only the shape is drawn, without the text (short of room).
    pub compact: bool,
}

/// Time limits the time button cycles through, in game seconds (0 = none).
pub(crate) const TIME_LIMITS: [u32; 6] = [0, 240, 360, 480, 600, 900];

// --- View state, geometry and hit testing -------------------------------------

/// What is under the pointer.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Hover {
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
pub(crate) struct ViewState<'a> {
    pub doc: Option<&'a BuildOrder>,
    pub layout: &'a Layout,
    pub options: &'a Options,
    pub buttons: &'a [Button],
    /// Number of each item among those of its kind (see `layout::ordinals`).
    pub ordinals: &'a [Vec<u16>],
    /// Number of each step (see `Options::numbers`).
    pub numbers: &'a [Vec<u32>],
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
pub(crate) struct Drop {
    pub event: usize,
    /// Position along the timeline and the frame it stands for.
    pub t: f32,
    pub frame: u32,
    /// Why it cannot go there (the tech tree), if it cannot.
    pub blocked: Option<String>,
}

/// Length of the visible part of the timeline (or of the columns).
pub(crate) fn viewport_len(l: &Layout, width: f32, height: f32) -> f32 {
    if l.horizontal { width } else { (height - HEADER_H - FOOTER_H).max(0.0) }
}

/// Height of the content area between the header and the status bar.
pub(crate) fn body_height(height: f32) -> f32 {
    (height - HEADER_H - FOOTER_H).max(0.0)
}

/// Window coordinate along the scrolling direction where the content starts.
pub(crate) fn view_origin(l: &Layout) -> f32 {
    if l.horizontal { 0.0 } else { HEADER_H }
}

/// Pointer coordinate along the scrolling direction.
pub(crate) fn along(l: &Layout, x: f32, y: f32) -> f32 {
    if l.horizontal { x } else { y }
}

/// Position along the timeline (content coordinates) of a viewer point.
pub(crate) fn t_at(l: &Layout, scroll: f32, x: f32, y: f32) -> f32 {
    if l.horizontal { x + scroll } else { y - HEADER_H + scroll }
}

/// Rectangle of the scroll bar thumb, if the content needs scrolling.
pub(crate) fn scroll_thumb(l: &Layout, scroll: f32, width: f32, height: f32) -> Option<D2D_RECT_F> {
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
pub(crate) fn on_scrollbar(l: &Layout, x: f32, y: f32, width: f32, height: f32) -> bool {
    let bottom = height - FOOTER_H;
    if l.horizontal { y >= bottom - SCROLLBAR_W && y < bottom } else { x >= width - SCROLLBAR_W && y > HEADER_H && y < bottom }
}

/// Card under the pointer (window coordinates).
pub(crate) fn card_at(l: &Layout, scroll: f32, x: f32, y: f32, height: f32) -> Option<usize> {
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

pub(crate) fn branch_rects(l: &Layout, scroll: f32, branches: &[Branch]) -> Vec<Option<D2D_RECT_F>> {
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
pub(crate) fn branch_at(l: &Layout, scroll: f32, branches: &[Branch], x: f32, y: f32) -> Option<usize> {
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
pub(crate) fn paint(p: &Painter, g: &Gfx, v: &ViewState, width: f32, height: f32) {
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

/// Draws a text centred in a box (for formats aligned to the left).
pub(crate) fn centered(p: &Painter, g: &Gfx, text: &str, format: &IDWriteTextFormat, r: D2D_RECT_F, color: D2D1_COLOR_F) {
    let w = g.measure(text, format);
    let x = ((r.left + r.right - w) / 2.0).round();
    p.text(text, format, rect(x, r.top, x + w + 2.0, r.bottom), color);
}
