//! On-screen layout of the build order.
//!
//! The layout is computed once per change (replay, filters, zoom, visible
//! players or width), never per frame.
//!
//! **Common view:** a shared central timeline. Vertical position comes from a
//! monotonic time-to-height function shared by both players, so two cards at
//! the same height happened at the same time. It is proportional to time
//! except in two cases:
//!
//! - if a card would overlap the previous one on its side, the whole timeline
//!   moves down just enough;
//! - long gaps without events are compressed and marked on the axis.
//!
//! **Separate view:** one column per player with its cards stacked, each
//! column at its own pace.

use rep_core::build_order::{BuildOrder, Event, Item, Status};
use rep_core::data;

/// Card height, in logical pixels.
pub const CARD_H: f32 = 44.0;
/// Vertical gap between stacked cards.
pub const CARD_GAP: f32 = 6.0;
/// Width of the central axis (time marks) in the common view.
pub const AXIS_W: f32 = 72.0;
/// Maximum card width.
pub const CARD_MAX_W: f32 = 330.0;
/// Outer padding of the content.
pub const PAD: f32 = 20.0;
/// Top margin of the content (leaves room for the column names).
pub const TOP: f32 = 34.0;
/// Pixels per game second at zoom 1.
const BASE_PX_PER_SEC: f32 = 4.0;
/// Largest gap in pixels before it is compressed (at zoom 1).
const MAX_GAP: f32 = 150.0;

/// How the players are laid out.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    /// One shared timeline for one or two players.
    Common,
    /// One column per player.
    Separate,
}

/// Visual category of a card.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Worker,
    Unit,
    Building,
    Research,
}

/// Category of an event; `worker` is the player's worker unit ID.
pub fn category(e: &Event, worker: u16) -> Category {
    match e.item {
        Item::Unit(id) if id == worker => Category::Worker,
        Item::Unit(_) => Category::Unit,
        Item::Building(_) => Category::Building,
        Item::Tech(_) | Item::Upgrade(_) => Category::Research,
    }
}

/// What is shown. The user changes it with the toolbar or the keyboard.
#[derive(Clone, Copy, PartialEq)]
pub struct Options {
    pub mode: ViewMode,
    pub workers: bool,
    pub units: bool,
    pub buildings: bool,
    pub research: bool,
    /// Also show cancelled orders (dimmed).
    pub cancelled: bool,
    /// Time limit in game seconds (0 = no limit).
    pub time_limit: u32,
    pub zoom: f32,
    /// Visible players (index into `BuildOrder::players`).
    pub visible: [bool; 8],
}

impl Default for Options {
    fn default() -> Self {
        Self {
            mode: ViewMode::Common,
            workers: true,
            units: true,
            buildings: true,
            research: true,
            cancelled: false,
            time_limit: 0,
            zoom: 1.0,
            visible: [true; 8],
        }
    }
}

impl Options {
    /// Tells whether an event passes the current filters.
    pub fn shows(&self, e: &Event, worker: u16) -> bool {
        let status_ok = e.status == Status::Ok || (self.cancelled && e.status == Status::Cancelled);
        let in_time = self.time_limit == 0 || e.frame <= self.time_limit * 1000 / rep_core::build_order::MS_PER_FRAME;
        let cat = match category(e, worker) {
            Category::Worker => self.workers,
            Category::Unit => self.units,
            Category::Building => self.buildings,
            Category::Research => self.research,
        };
        status_ok && in_time && cat
    }
}

/// Side or column a card sits in.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Column,
}

/// A positioned card.
pub struct Card {
    /// Index into `BuildOrder::players`.
    pub player: usize,
    /// Index into that player's events.
    pub event: usize,
    pub side: Side,
    pub x: f32,
    pub y: f32,
    pub w: f32,
}

/// Column header (the player's name above their cards).
pub struct ColumnHead {
    pub player: usize,
    pub x: f32,
    pub w: f32,
    pub align_right: bool,
}

/// A compressed time span on the axis.
pub struct Break {
    pub y0: f32,
    pub y1: f32,
    pub seconds: u32,
}

/// Result of a layout pass, in content coordinates (before scrolling).
pub struct Layout {
    pub cards: Vec<Card>,
    pub heads: Vec<ColumnHead>,
    /// Knots of the time-to-height function as (frame, y), increasing in
    /// both. Empty in the separate view.
    pub knots: Vec<(u32, f32)>,
    pub breaks: Vec<Break>,
    /// Axis centre in the common view.
    pub axis_x: f32,
    pub height: f32,
    pub mode: ViewMode,
}

impl Layout {
    /// A layout with nothing in it.
    pub fn empty() -> Self {
        Self {
            cards: Vec::new(),
            heads: Vec::new(),
            knots: Vec::new(),
            breaks: Vec::new(),
            axis_x: 0.0,
            height: 0.0,
            mode: ViewMode::Common,
        }
    }

    /// Height of a frame in the common view, interpolated between knots.
    pub fn y_of_frame(&self, frame: u32) -> Option<f32> {
        let k = &self.knots;
        let first = *k.first()?;
        if frame <= first.0 {
            return Some(first.1);
        }
        let i = k.partition_point(|&(f, _)| f <= frame);
        if i >= k.len() {
            return None;
        }
        let (f0, y0) = k[i - 1];
        let (f1, y1) = k[i];
        // Interpolating inside a pushed span works the same way: it stays monotonic.
        Some(y0 + (y1 - y0) * (frame - f0) as f32 / (f1 - f0).max(1) as f32)
    }

    /// Frame at a given height (inverse of `y_of_frame`).
    pub fn frame_at(&self, y: f32) -> Option<u32> {
        let k = &self.knots;
        let first = *k.first()?;
        if y <= first.1 {
            return Some(first.0);
        }
        let i = k.partition_point(|&(_, ky)| ky <= y);
        if i >= k.len() {
            return Some(k.last()?.0);
        }
        let (f0, y0) = k[i - 1];
        let (f1, y1) = k[i];
        Some(f0 + ((f1 - f0) as f32 * (y - y0) / (y1 - y0).max(0.001)) as u32)
    }
}

/// Indices of the visible players, in order.
pub fn visible_players(doc: &BuildOrder, o: &Options) -> Vec<usize> {
    (0..doc.players.len()).filter(|&i| o.visible.get(i).copied().unwrap_or(true)).collect()
}

/// Lays out the build order for a content area `width` pixels wide.
pub fn build(doc: &BuildOrder, o: &Options, width: f32) -> Layout {
    let players = visible_players(doc, o);
    // The common view compares two players; with more, the separate view is used.
    if o.mode == ViewMode::Common && (1..=2).contains(&players.len()) {
        build_common(doc, o, width, &players)
    } else {
        build_separate(doc, o, width, &players)
    }
}

/// Common view: shared timeline, cards on both sides of the axis.
fn build_common(doc: &BuildOrder, o: &Options, width: f32, players: &[usize]) -> Layout {
    let card_w = ((width - AXIS_W) / 2.0 - PAD).clamp(160.0, CARD_MAX_W);
    // With a single player the axis shifts so the whole view is centred.
    let axis_x = if players.len() == 1 { ((width - card_w) / 2.0).round() } else { (width / 2.0).round() };
    let left_x = axis_x - AXIS_W / 2.0 - card_w;
    let right_x = axis_x + AXIS_W / 2.0;
    let sides: Vec<(usize, Side)> = match players {
        [a] => vec![(*a, Side::Right)],
        [a, b] => vec![(*a, Side::Left), (*b, Side::Right)],
        _ => Vec::new(),
    };

    // Visible events of both sides, sorted by time.
    let mut items: Vec<(u32, usize, usize, Side)> = Vec::new();
    for &(p, side) in &sides {
        let pb = &doc.players[p];
        let worker = data::worker(pb.player.race);
        for (i, e) in pb.events.iter().enumerate() {
            if o.shows(e, worker) {
                items.push((e.frame, p, i, side));
            }
        }
    }
    items.sort_by_key(|&(f, p, i, _)| (f, p, i));

    let px_per_frame = BASE_PX_PER_SEC * o.zoom * rep_core::build_order::MS_PER_FRAME as f32 / 1000.0;
    let max_gap = MAX_GAP * o.zoom.sqrt();
    let step = CARD_H + CARD_GAP;
    let mut layout = Layout { axis_x, mode: ViewMode::Common, ..Layout::empty() };
    layout.knots.push((0, TOP));
    let (mut f0, mut y0) = (0u32, TOP);
    // Next free height on each side.
    let mut next_free = [TOP, TOP];
    for &(frame, p, i, side) in &items {
        let mut y = y0 + (frame - f0) as f32 * px_per_frame;
        if y - y0 > max_gap {
            let seconds = (frame - f0) * rep_core::build_order::MS_PER_FRAME / 1000;
            layout.breaks.push(Break { y0: y0 + 12.0, y1: y0 + max_gap - 12.0, seconds });
            y = y0 + max_gap;
        }
        let s = (side == Side::Right) as usize;
        y = y.max(next_free[s]);
        if frame > f0 || y > y0 {
            layout.knots.push((frame, y));
        }
        f0 = frame;
        y0 = y;
        next_free[s] = y + step;
        let x = if side == Side::Left { left_x } else { right_x };
        layout.cards.push(Card { player: p, event: i, side, x, y, w: card_w });
    }
    // End of the game (or of the time limit), so the axis reaches the last minute.
    let end = if o.time_limit > 0 {
        (o.time_limit * 1000 / rep_core::build_order::MS_PER_FRAME).min(doc.header.frames)
    } else {
        doc.header.frames
    };
    if end > f0 {
        let y = (y0 + (end - f0) as f32 * px_per_frame).min(y0 + max_gap).max(next_free[0].max(next_free[1]) - CARD_GAP);
        layout.knots.push((end, y));
        y0 = y;
    }
    layout.height = y0.max(next_free[0]).max(next_free[1]) + PAD;
    for &(p, side) in &sides {
        let (x, align_right) = if side == Side::Left { (left_x, true) } else { (right_x, false) };
        layout.heads.push(ColumnHead { player: p, x, w: card_w, align_right });
    }
    layout
}

/// Separate view: one column per player.
fn build_separate(doc: &BuildOrder, o: &Options, width: f32, players: &[usize]) -> Layout {
    let n = players.len().max(1) as f32;
    let col_w = ((width - PAD * (n + 1.0)) / n).clamp(140.0, CARD_MAX_W + 60.0);
    let total = col_w * n + PAD * (n - 1.0);
    let start = ((width - total) / 2.0).max(PAD);
    let mut layout = Layout { mode: ViewMode::Separate, ..Layout::empty() };
    let mut bottom = TOP;
    for (c, &p) in players.iter().enumerate() {
        let x = start + c as f32 * (col_w + PAD);
        let pb = &doc.players[p];
        let worker = data::worker(pb.player.race);
        let mut y = TOP;
        for (i, e) in pb.events.iter().enumerate() {
            if o.shows(e, worker) {
                layout.cards.push(Card { player: p, event: i, side: Side::Column, x, y, w: col_w });
                y += CARD_H + CARD_GAP;
            }
        }
        bottom = bottom.max(y);
        layout.heads.push(ColumnHead { player: p, x, w: col_w, align_right: false });
    }
    layout.height = bottom + PAD;
    layout
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Corpus replays. They are not under version control; without them the
    /// tests check nothing.
    fn corpus() -> Vec<BuildOrder> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/corpus");
        let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
        entries.filter_map(|e| std::fs::read(e.ok()?.path()).ok()).filter_map(|bytes| rep_core::parse(&bytes).ok()).collect()
    }

    /// Checks the layout invariants for one replay and set of options.
    fn check(doc: &BuildOrder, o: &Options) {
        let l = build(doc, o, 1084.0);
        // No card overlaps the previous one in its column.
        let mut by_column: std::collections::HashMap<u32, Vec<&Card>> = Default::default();
        for c in &l.cards {
            by_column.entry(c.x.to_bits()).or_default().push(c);
        }
        for cards in by_column.values() {
            for w in cards.windows(2) {
                assert!(w[1].y >= w[0].y + CARD_H, "overlapping cards in {}", doc.header.map_name);
            }
        }
        if l.mode != ViewMode::Common {
            return;
        }
        // Common view: time order holds across both sides.
        let frame = |c: &Card| doc.players[c.player].events[c.event].frame;
        for a in &l.cards {
            for b in &l.cards {
                if frame(a) < frame(b) {
                    assert!(a.y <= b.y, "time order broken in {}", doc.header.map_name);
                }
            }
        }
        // The knots of the time-to-height function increase.
        for w in l.knots.windows(2) {
            assert!(w[1].0 >= w[0].0 && w[1].1 >= w[0].1);
        }
        // Several orders on the same frame are stacked; the frame's height is
        // that of the last one, so it is never above any of them.
        for c in &l.cards {
            let y = l.y_of_frame(frame(c)).unwrap();
            assert!(y + 0.5 >= c.y, "y_of_frame above its card");
            assert!(y - c.y < (CARD_H + CARD_GAP) * 8.0, "y_of_frame too far from its card");
        }
        assert!(l.height >= l.cards.last().map_or(0.0, |c| c.y + CARD_H));
    }

    #[test]
    fn layouts_are_consistent() {
        for doc in corpus() {
            for mode in [ViewMode::Common, ViewMode::Separate] {
                for zoom in [0.25, 1.0, 8.0] {
                    check(&doc, &Options { mode, zoom, ..Options::default() });
                }
                check(&doc, &Options { mode, workers: false, cancelled: true, time_limit: 360, ..Options::default() });
            }
        }
    }

    #[test]
    fn single_player_is_centered() {
        let Some(doc) = corpus().into_iter().find(|d| d.is_1v1()) else { return };
        let mut o = Options::default();
        o.visible[0] = false;
        let l = build(&doc, &o, 1084.0);
        let c = &l.cards[0];
        let left_margin = l.axis_x - AXIS_W / 2.0;
        let right_margin = 1084.0 - (c.x + c.w);
        assert!((left_margin - right_margin).abs() < 2.0);
    }
}
