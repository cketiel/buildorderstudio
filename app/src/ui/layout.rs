//! On-screen layout of the build order.
//!
//! The layout is computed once per change (replay, filters, zoom, visible
//! players, orientation or size), never per frame.
//!
//! **Common view:** a shared timeline with one player on each side of it,
//! vertical (time grows downwards) or horizontal (time grows to the right).
//! Position along the timeline comes from a monotonic time-to-position
//! function shared by both players, so two cards at the same place happened
//! at the same time. It is proportional to time except in three cases:
//!
//! - the span from the origin (0:00) to the first card is always short, so the
//!   first card sits at the start whatever its time;
//! - if a card would overlap the previous one on its side, the whole timeline
//!   moves on just enough;
//! - long gaps without events are compressed and marked on the axis.
//!
//! In the horizontal timeline each side has several rows of cards, so
//! simultaneous orders sit one above the other instead of pushing the
//! timeline.
//!
//! **Separate view:** one column per player with its cards stacked, each
//! column at its own pace.
//!
//! Coordinates are content coordinates, before scrolling. In the common view,
//! `t` is the position along the time axis (y when vertical, x when
//! horizontal) and `c` the position across it.

use replay::build_order::{BuildOrder, Event, Item, MS_PER_FRAME, Status};
use replay::data;

/// Card height, in logical pixels.
pub const CARD_H: f32 = 44.0;
/// Gap between neighbouring cards.
pub const CARD_GAP: f32 = 6.0;
/// Narrowest and widest card. Between them, the width is what the widest
/// text of the replay needs (see `view::card_width`), the same for every card.
pub const CARD_MIN_W: f32 = 150.0;
pub const CARD_MAX_W: f32 = 270.0;
/// Outer padding of the content.
pub const PAD: f32 = 20.0;
/// Top margin of the content (leaves room for the column names).
pub const TOP: f32 = 34.0;
/// Width of the scroll bar strip.
pub const SCROLLBAR_W: f32 = 12.0;
/// Distance along the time axis from a card's leading edge to the point that
/// marks its moment.
pub const ANCHOR: f32 = CARD_H / 2.0;
/// Room for an exact time label such as "12:34 (17654)".
pub const LABEL_W: f32 = 92.0;
/// Height of an exact time label.
pub const LABEL_H: f32 = 16.0;
/// Spacing of the duration lanes.
pub const LANE: f32 = 8.0;
/// Duration lanes per side; more simultaneous items share the last ones.
pub const MAX_LANES: usize = 8;
/// Room for the player names next to the rows of the horizontal timeline.
const HEAD_H: f32 = 26.0;
/// Most rows per side in the horizontal timeline.
const MAX_ROWS: usize = 4;
/// Pixels per game second at zoom 1.
const BASE_PX_PER_SEC: f32 = 4.0;
/// Largest gap in pixels before it is compressed (at zoom 1).
const MAX_GAP: f32 = 150.0;
/// Length of the lead from the origin (0:00) to the first card.
const LEAD_V: f32 = 30.0;
const LEAD_H: f32 = 56.0;

/// How the players are laid out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ViewMode {
    /// One shared timeline for one or two players.
    Common,
    /// One column per player.
    Separate,
}

/// Direction of the shared timeline.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Orientation {
    /// Time grows downwards; the players are left and right of the axis.
    Vertical,
    /// Time grows to the right; the players are above and below the axis.
    Horizontal,
}

/// Visual category of a card.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Worker,
    Unit,
    Building,
    Research,
    /// A worker sent to scout: drawn as a dashed ring, not a card.
    Scout,
}

/// Category of an event; `worker` is the player's worker unit ID.
pub fn category(e: &Event, worker: u16) -> Category {
    match e.item {
        Item::Unit(id) if id == worker => Category::Worker,
        Item::Unit(_) => Category::Unit,
        Item::Building(_) => Category::Building,
        Item::Tech(_) | Item::Upgrade(_) => Category::Research,
        Item::Scout => Category::Scout,
    }
}

/// What is shown and how. The user changes it with the menus, the toolbar or
/// the keyboard.
#[derive(Clone, Copy, PartialEq)]
pub struct Options {
    pub mode: ViewMode,
    pub orientation: Orientation,
    pub workers: bool,
    pub units: bool,
    pub buildings: bool,
    pub research: bool,
    /// Also show cancelled orders (dimmed).
    pub cancelled: bool,
    /// Also show orders the game turned down (as ghost cards).
    pub failed: bool,
    /// Show how long each item takes, next to the axis.
    pub durations: bool,
    /// Marks beside the steps: when the next unit entered the production
    /// queue, and the click of a building (before the worker got there).
    pub queues: bool,
    /// When a worker was sent to scout: a special step on the axis.
    pub scouting: bool,
    /// Time limit in game seconds (0 = no limit).
    pub time_limit: u32,
    /// Only the first steps of each player (0 = all). Never set together
    /// with `time_limit`: the view follows one or the other.
    pub step_limit: u32,
    pub zoom: f32,
    /// Visible players (index into `BuildOrder::players`).
    pub visible: [bool; 8],
}

impl Default for Options {
    fn default() -> Self {
        Self {
            mode: ViewMode::Common,
            orientation: Orientation::Vertical,
            // A build order is about what gets built: workers are hidden by default.
            workers: false,
            units: true,
            buildings: true,
            research: true,
            cancelled: false,
            failed: false,
            durations: false,
            queues: true,
            scouting: true,
            time_limit: 0,
            step_limit: 0,
            zoom: 1.0,
            visible: [true; 8],
        }
    }
}

impl Options {
    /// Tells whether an event passes the current filters.
    pub fn shows(&self, e: &Event, worker: u16) -> bool {
        // A lost item was built, so it always shows (dimmed); a cancelled or
        // failed one only on request.
        let status_ok = match e.status {
            Status::Ok | Status::Lost => true,
            Status::Cancelled => self.cancelled,
            Status::Rejected | Status::SupplyBlocked | Status::NoResources | Status::Impossible => self.failed,
        };
        let in_time = self.time_limit == 0 || e.frame <= self.time_limit * 1000 / MS_PER_FRAME;
        let cat = match category(e, worker) {
            Category::Worker => self.workers,
            Category::Unit => self.units,
            Category::Building => self.buildings,
            Category::Research => self.research,
            Category::Scout => self.scouting,
        };
        status_ok && in_time && cat
    }

    /// The events of a player that get a card, each with how many identical
    /// attempts it stands for: failed orders repeated in a row (seven clicks
    /// on a Probe with no supply) make a single card. One value per event;
    /// 0 = no card.
    pub fn cards_of(&self, events: &[Event], worker: u16) -> Vec<u16> {
        let mut out = vec![0u16; events.len()];
        // The card a run of failed attempts adds to, and the run's last frame.
        let mut run: Option<(usize, u32)> = None;
        for (i, e) in events.iter().enumerate() {
            if !self.shows(e, worker) {
                continue;
            }
            if failed(e.status)
                && let Some((k, last)) = run
                && events[k].item == e.item
                && events[k].status == e.status
                && e.frame - last <= REPEAT_FRAMES
            {
                out[k] += 1;
                run = Some((k, e.frame));
                continue;
            }
            out[i] = 1;
            run = failed(e.status).then_some((i, e.frame));
        }
        if self.step_limit > 0 {
            for c in out.iter_mut().filter(|c| **c > 0).skip(self.step_limit as usize) {
                *c = 0;
            }
        }
        out
    }

    /// How many steps of each player the view shows (hidden players too).
    pub fn counts(&self, doc: &BuildOrder) -> Vec<u32> {
        doc.players
            .iter()
            .map(|pb| self.cards_of(&pb.events, data::worker(pb.player.race)).iter().filter(|&&c| c > 0).count() as u32)
            .collect()
    }

    /// Frame of the last step the view shows among the visible players:
    /// the time a step limit reaches.
    pub fn reach(&self, doc: &BuildOrder) -> Option<u32> {
        doc.players
            .iter()
            .enumerate()
            .filter(|(i, _)| self.visible.get(*i).copied().unwrap_or(true))
            .filter_map(|(_, pb)| {
                let cards = self.cards_of(&pb.events, data::worker(pb.player.race));
                pb.events.iter().zip(&cards).filter(|(_, c)| **c > 0).map(|(e, _)| e.frame).next_back()
            })
            .max()
    }
}

/// Failed attempts closer than this (three seconds) join the same card.
const REPEAT_FRAMES: u32 = 72;

/// The order did not go through: the game turned it down.
pub fn failed(status: Status) -> bool {
    matches!(status, Status::Rejected | Status::SupplyBlocked | Status::NoResources | Status::Impossible)
}

/// Side or column a card sits in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    /// Left of a vertical axis, above a horizontal one.
    First,
    /// Right of a vertical axis, below a horizontal one.
    Second,
    /// A column of the separate view.
    Column,
}

impl Side {
    /// Direction away from the axis: -1 for the first side, +1 otherwise.
    pub fn sign(self) -> f32 {
        if self == Side::First { -1.0 } else { 1.0 }
    }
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
    pub h: f32,
    /// Row of the side, counted from the axis (horizontal timeline only).
    pub row: usize,
    /// Duration lane, if the item's duration is shown.
    pub lane: Option<usize>,
    /// The icon sits on the right (cards left of a vertical axis).
    pub mirrored: bool,
    /// Identical failed attempts the card stands for (1 = just this one).
    pub repeats: u16,
}

/// Column header (the player's name next to their cards).
pub struct ColumnHead {
    pub player: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub align_right: bool,
}

/// A compressed time span on the axis.
pub struct Break {
    pub t0: f32,
    pub t1: f32,
    pub seconds: u32,
    /// The lead from the origin (0:00) to the first card.
    pub origin: bool,
}

/// The band around the axis of the common view, as distances from its centre.
#[derive(Clone, Copy, Default)]
pub struct Band {
    /// Where the first duration lane is.
    pub lanes_at: f32,
    /// Where the exact time labels start.
    pub labels_at: f32,
    /// Half the band: where the cards (or their first row) start.
    pub half: f32,
}

/// Result of a layout pass, in content coordinates (before scrolling).
pub struct Layout {
    pub cards: Vec<Card>,
    pub heads: Vec<ColumnHead>,
    /// Knots of the time-to-position function as (frame, t), increasing in
    /// both. `t` is a card's leading edge; its moment is at `t + ANCHOR`.
    /// Empty in the separate view.
    pub knots: Vec<(u32, f32)>,
    pub breaks: Vec<Break>,
    /// Position of the axis centre across the timeline (x when vertical, y
    /// when horizontal).
    pub axis: f32,
    pub band: Band,
    /// Width of every card.
    pub card_w: f32,
    /// The common view is horizontal.
    pub horizontal: bool,
    /// Extent of the content along the scrolling direction.
    pub length: f32,
    /// Extent of the content across it.
    pub cross: f32,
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
            axis: 0.0,
            band: Band::default(),
            card_w: CARD_MIN_W,
            horizontal: false,
            length: 0.0,
            cross: 0.0,
            mode: ViewMode::Common,
        }
    }

    /// Position of a card along the time axis (its leading edge).
    pub fn t_of(&self, c: &Card) -> f32 {
        if self.horizontal { c.x } else { c.y }
    }

    /// Position of a frame along the time axis, interpolated between knots.
    /// `None` past the end of the timeline.
    pub fn t_of_frame(&self, frame: u32) -> Option<f32> {
        let k = &self.knots;
        let first = *k.first()?;
        if frame <= first.0 {
            return Some(first.1);
        }
        let i = k.partition_point(|&(f, _)| f <= frame);
        if i >= k.len() {
            let last = *k.last()?;
            return (frame == last.0).then_some(last.1);
        }
        let (f0, t0) = k[i - 1];
        let (f1, t1) = k[i];
        // Interpolating inside a pushed span works the same way: it stays monotonic.
        Some(t0 + (t1 - t0) * (frame - f0) as f32 / (f1 - f0).max(1) as f32)
    }

    /// Frame at a position along the time axis (inverse of `t_of_frame`).
    pub fn frame_at(&self, t: f32) -> Option<u32> {
        let k = &self.knots;
        let first = *k.first()?;
        if t <= first.1 {
            return Some(first.0);
        }
        let i = k.partition_point(|&(_, kt)| kt <= t);
        if i >= k.len() {
            return Some(k.last()?.0);
        }
        let (f0, t0) = k[i - 1];
        let (f1, t1) = k[i];
        Some(f0 + ((f1 - f0) as f32 * (t - t0) / (t1 - t0).max(0.001)) as u32)
    }
}

/// Indices of the visible players, in order.
pub fn visible_players(doc: &BuildOrder, o: &Options) -> Vec<usize> {
    (0..doc.players.len()).filter(|&i| o.visible.get(i).copied().unwrap_or(true)).collect()
}

/// Lays out the build order for a content area of `width` x `height`
/// logical pixels (the scroll bar strip included). `card_w` is the width the
/// card texts need.
pub fn build(doc: &BuildOrder, o: &Options, width: f32, height: f32, card_w: f32) -> Layout {
    let players = visible_players(doc, o);
    let card_w = card_w.clamp(CARD_MIN_W, CARD_MAX_W);
    // The common view compares two players; with more, the separate view is used.
    if o.mode == ViewMode::Common && (1..=2).contains(&players.len()) {
        build_common(doc, o, &players, width, height, card_w)
    } else {
        build_separate(doc, o, width - SCROLLBAR_W, &players, card_w)
    }
}

/// Unit ID of the Overlord, which Zerg players start with.
const OVERLORD: u16 = 42;

/// Number of each item among those of its kind the player has, counting what
/// they start the game with (four workers, a town hall and, for Zerg, an
/// Overlord): the second Gateway is 2, the first Nexus ordered is 2.
///
/// One list per player, one value per event; 0 means no number is shown,
/// because the player only ever has one of that item, the item is a
/// research, or the order was not carried out.
pub fn ordinals(doc: &BuildOrder) -> Vec<Vec<u16>> {
    doc.players
        .iter()
        .map(|pb| {
            let worker = data::worker(pb.player.race);
            let key = |item: Item| match item {
                Item::Unit(id) | Item::Building(id) => Some(id),
                _ => None,
            };
            let initial = |id: u16| -> u16 {
                if id == worker {
                    4
                } else if is_own_hall(pb.player.race, id) || (id == OVERLORD && pb.player.race == replay::header::Race::Zerg) {
                    1
                } else {
                    0
                }
            };
            let mut totals: std::collections::HashMap<u16, u16> = Default::default();
            for e in pb.events.iter().filter(|e| matches!(e.status, Status::Ok | Status::Lost)) {
                if let Some(id) = key(e.item) {
                    *totals.entry(id).or_insert_with(|| initial(id)) += 1;
                }
            }
            let mut seen: std::collections::HashMap<u16, u16> = Default::default();
            pb.events
                .iter()
                .map(|e| match key(e.item) {
                    // Scouts are numbered in order, even a single one.
                    _ if e.item == Item::Scout => {
                        let n = seen.entry(u16::MAX).or_insert(0);
                        *n += 1;
                        *n
                    }
                    Some(id) if matches!(e.status, Status::Ok | Status::Lost) => {
                        let n = seen.entry(id).or_insert_with(|| initial(id));
                        *n += 1;
                        if totals.get(&id).copied().unwrap_or(0) > 1 { *n } else { 0 }
                    }
                    _ => 0,
                })
                .collect()
        })
        .collect()
}

/// Tells whether a unit is the town hall a race starts with (Command Center,
/// Hatchery or Nexus).
fn is_own_hall(race: replay::header::Race, id: u16) -> bool {
    use replay::header::Race;
    matches!((race, id), (Race::Terran, 106) | (Race::Zerg, 131) | (Race::Protoss, 154))
}

/// An item of the common view: (frame, player, event, side).
type Item4 = (u32, usize, usize, Side);

/// Gives each item whose duration is shown a lane next to the axis, so bars
/// that overlap in time sit side by side. Returns the lanes and the number of
/// lanes used.
fn assign_lanes(doc: &BuildOrder, items: &[Item4]) -> (Vec<Option<usize>>, usize) {
    let mut ends = [[0u32; MAX_LANES]; 2];
    let mut used = 0;
    let lanes = items
        .iter()
        .map(|&(_, p, i, side)| {
            let e = &doc.players[p].events[i];
            if e.status == Status::Rejected
                || e.status == Status::SupplyBlocked
                || e.status == Status::Impossible
                || e.done_frame <= e.frame
            {
                return None;
            }
            // A lost item keeps its lane until it is known to be gone.
            let last = match e.status {
                Status::Lost => e.end_frame.unwrap_or(0).max(e.done_frame),
                _ => e.done_frame,
            };
            let ends = &mut ends[(side == Side::Second) as usize];
            // The first free lane; if none is, the one that frees up first.
            let k = ends.iter().position(|&end| end <= e.frame).unwrap_or_else(|| (0..MAX_LANES).min_by_key(|&k| ends[k]).unwrap_or(0));
            ends[k] = last;
            used = used.max(k + 1);
            Some(k)
        })
        .collect();
    (lanes, used)
}

/// Common view: shared timeline, cards on both sides of the axis.
fn build_common(doc: &BuildOrder, o: &Options, players: &[usize], width: f32, height: f32, fit_w: f32) -> Layout {
    let horizontal = o.orientation == Orientation::Horizontal;
    let sides: Vec<(usize, Side)> = match players {
        [a] => vec![(*a, Side::Second)],
        // A line shown for reference (the opponent's) goes on the left.
        [a, b] if doc.players[*b].reference => vec![(*b, Side::First), (*a, Side::Second)],
        [a, b] => vec![(*a, Side::First), (*b, Side::Second)],
        _ => Vec::new(),
    };

    // Visible events of both sides, sorted by time.
    let mut items: Vec<Item4> = Vec::new();
    let mut repeats: Vec<Vec<u16>> = vec![Vec::new(); doc.players.len()];
    for &(p, side) in &sides {
        let pb = &doc.players[p];
        repeats[p] = o.cards_of(&pb.events, data::worker(pb.player.race));
        for (i, e) in pb.events.iter().enumerate() {
            if repeats[p][i] > 0 {
                items.push((e.frame, p, i, side));
            }
        }
    }
    items.sort_by_key(|&(f, p, i, _)| (f, p, i));
    let (lanes, lanes_used) = if o.durations { assign_lanes(doc, &items) } else { (vec![None; items.len()], 0) };

    // The band around the axis: time marks in the middle, then the duration
    // lanes, then the exact time labels.
    let lanes_at = if horizontal { 12.0 } else { 26.0 };
    let lanes_w = if o.durations { lanes_used.max(1) as f32 * LANE + 4.0 } else { 0.0 };
    let labels_at = lanes_at + lanes_w;
    let row_step = CARD_H + CARD_GAP;
    let (rows, half, axis, card_w, cross) = if horizontal {
        let avail = height - SCROLLBAR_W;
        let half_for = |rows: usize| labels_at + rows as f32 * LABEL_H + 6.0;
        let need = |rows: usize| 2.0 * (HEAD_H + rows as f32 * row_step + half_for(rows));
        let rows = (1..=MAX_ROWS).rev().find(|&r| need(r) <= avail).unwrap_or(1);
        let half = half_for(rows);
        let axis = if need(rows) <= avail { (avail / 2.0).round() } else { HEAD_H + rows as f32 * row_step + half };
        (rows, half, axis, fit_w, avail.max(need(rows)))
    } else {
        let width = width - SCROLLBAR_W;
        let half = labels_at + LABEL_W + 10.0;
        let card_w = ((width - 2.0 * half) / 2.0 - PAD).clamp(CARD_MIN_W, fit_w);
        // With a single player the axis shifts so the whole view is centred.
        let axis = if players.len() == 1 { ((width - card_w) / 2.0).round() } else { (width / 2.0).round() };
        (1, half, axis, card_w, width)
    };
    // Position of a card across the timeline.
    let cross_of = |side: Side, row: usize| -> f32 {
        let near = half + row as f32 * row_step;
        match (horizontal, side) {
            (false, Side::First) => axis - half - card_w,
            (false, _) => axis + half,
            (true, Side::First) => axis - near - CARD_H,
            (true, _) => axis + near,
        }
    };

    let px_per_frame = BASE_PX_PER_SEC * o.zoom * MS_PER_FRAME as f32 / 1000.0;
    let max_gap = MAX_GAP * o.zoom.sqrt();
    let (start, lead, extent) = if horizontal { (PAD, LEAD_H, card_w) } else { (TOP, LEAD_V, CARD_H) };
    let step = extent + CARD_GAP;
    let mut layout =
        Layout { axis, band: Band { lanes_at, labels_at, half }, card_w, horizontal, cross, mode: ViewMode::Common, ..Layout::empty() };
    layout.knots.push((0, start));
    let (mut f0, mut t0) = (0u32, start);
    // Next free position of each row, per side.
    let mut next_free = [[start; MAX_ROWS]; 2];
    for (k, &(frame, p, i, side)) in items.iter().enumerate() {
        let mut t = t0 + (frame - f0) as f32 * px_per_frame;
        let limit = if k == 0 { lead } else { max_gap };
        if t - t0 > limit {
            let seconds = (frame - f0) * MS_PER_FRAME / 1000;
            layout.breaks.push(if k == 0 {
                Break { t0: start, t1: start + lead, seconds, origin: true }
            } else {
                Break { t0: t0 + 12.0, t1: t0 + max_gap - 12.0, seconds, origin: false }
            });
            t = t0 + limit;
        }
        // The first row that is free by then; if none is, the timeline moves
        // on to the first one that frees up.
        let free = &mut next_free[(side == Side::Second) as usize][..rows];
        let row = match free.iter().position(|&v| v <= t) {
            Some(r) => r,
            None => {
                let r = (0..rows).min_by(|&a, &b| free[a].total_cmp(&free[b])).unwrap_or(0);
                t = free[r];
                r
            }
        };
        if frame > f0 || t > t0 {
            layout.knots.push((frame, t));
        }
        f0 = frame;
        t0 = t;
        free[row] = t + step;
        let c = cross_of(side, row);
        let (x, y, w, h) = if horizontal { (t, c, card_w, CARD_H) } else { (c, t, card_w, CARD_H) };
        let mirrored = !horizontal && side == Side::First;
        layout.cards.push(Card { player: p, event: i, side, x, y, w, h, row, lane: lanes[k], mirrored, repeats: repeats[p][i] });
    }
    let furthest = next_free.iter().flatten().fold(start, |a, &b| a.max(b));
    // End of the game (or of the time limit), so the axis reaches the last minute.
    let end = if o.time_limit > 0 {
        (o.time_limit * 1000 / MS_PER_FRAME).min(doc.header.frames)
    } else if o.step_limit > 0 {
        o.reach(doc).unwrap_or(0)
    } else {
        doc.header.frames
    };
    if end > f0 {
        let t = (t0 + (end - f0) as f32 * px_per_frame).min(t0 + max_gap).max(furthest - CARD_GAP);
        layout.knots.push((end, t));
        t0 = t;
    }
    layout.length = t0.max(furthest) + PAD + if horizontal { ANCHOR } else { 0.0 };

    for &(p, side) in &sides {
        layout.heads.push(if horizontal {
            let y = match side {
                Side::First => axis - half - rows as f32 * row_step + CARD_GAP - HEAD_H,
                _ => axis + half + rows as f32 * row_step - CARD_GAP + 4.0,
            };
            ColumnHead { player: p, x: PAD, y, w: 480.0, align_right: false }
        } else {
            ColumnHead { player: p, x: cross_of(side, 0), y: TOP - 28.0, w: card_w, align_right: side == Side::First }
        });
    }
    layout
}

/// Separate view: one column per player.
fn build_separate(doc: &BuildOrder, o: &Options, width: f32, players: &[usize], fit_w: f32) -> Layout {
    let n = players.len().max(1) as f32;
    // Columns as wide as the cards need, narrower only if the window is.
    let col_w = ((width - PAD * (n + 1.0)) / n).clamp(120.0, fit_w);
    let gap = PAD * 2.0;
    let total = col_w * n + gap * (n - 1.0);
    let start = ((width - total) / 2.0).max(PAD);
    let mut layout = Layout { mode: ViewMode::Separate, card_w: col_w, cross: width, ..Layout::empty() };
    let mut bottom = TOP;
    for (c, &p) in players.iter().enumerate() {
        let x = start + c as f32 * (col_w + gap);
        let pb = &doc.players[p];
        let repeats = o.cards_of(&pb.events, data::worker(pb.player.race));
        let mut y = TOP;
        for (i, &n) in repeats.iter().enumerate() {
            if n > 0 {
                layout.cards.push(Card {
                    player: p,
                    event: i,
                    side: Side::Column,
                    x,
                    y,
                    w: col_w,
                    h: CARD_H,
                    row: 0,
                    lane: None,
                    mirrored: false,
                    repeats: n,
                });
                y += CARD_H + CARD_GAP;
            }
        }
        bottom = bottom.max(y);
        layout.heads.push(ColumnHead { player: p, x, y: TOP - 28.0, w: col_w, align_right: false });
    }
    layout.length = bottom + PAD;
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
        entries.filter_map(|e| std::fs::read(e.ok()?.path()).ok()).filter_map(|bytes| replay::parse(&bytes).ok()).collect()
    }

    /// Checks the layout invariants for one replay and set of options.
    fn check(doc: &BuildOrder, o: &Options) {
        let l = build(doc, o, 1084.0, 700.0, 200.0);
        // No card overlaps the previous one in its row or column.
        let mut lines: std::collections::HashMap<u32, Vec<&Card>> = Default::default();
        for c in &l.cards {
            let key = if l.horizontal { c.y } else { c.x };
            lines.entry(key.to_bits()).or_default().push(c);
        }
        for cards in lines.values() {
            for w in cards.windows(2) {
                let (a, b) = (l.t_of(w[0]), l.t_of(w[1]));
                let extent = if l.horizontal { w[0].w } else { w[0].h };
                assert!(b >= a + extent, "overlapping cards in {}", doc.header.map_name);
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
                    assert!(l.t_of(a) <= l.t_of(b), "time order broken in {}", doc.header.map_name);
                }
            }
        }
        // The knots of the time-to-position function increase.
        for w in l.knots.windows(2) {
            assert!(w[1].0 >= w[0].0 && w[1].1 >= w[0].1);
        }
        // Several orders on the same frame are stacked; the frame's position
        // is that of the last one, so it is never before any of them.
        for c in &l.cards {
            let t = l.t_of_frame(frame(c)).unwrap();
            assert!(t + 0.5 >= l.t_of(c), "t_of_frame before its card");
            assert!(t - l.t_of(c) < (l.card_w + CARD_GAP) * 8.0, "t_of_frame too far from its card");
        }
        // The first card is close to the origin, whatever its time.
        if let Some(c) = l.cards.first() {
            assert!(l.t_of(c) - l.knots[0].1 <= LEAD_H + 0.5, "first card far from the origin");
        }
        let last_end = l.cards.iter().map(|c| l.t_of(c) + if l.horizontal { c.w } else { c.h }).fold(0.0, f32::max);
        assert!(l.length >= last_end);
    }

    #[test]
    fn layouts_are_consistent() {
        for doc in corpus() {
            for mode in [ViewMode::Common, ViewMode::Separate] {
                for orientation in [Orientation::Vertical, Orientation::Horizontal] {
                    for zoom in [0.25, 1.0, 8.0] {
                        check(&doc, &Options { mode, orientation, zoom, ..Options::default() });
                    }
                    let o = Options {
                        mode,
                        orientation,
                        workers: true,
                        cancelled: true,
                        durations: true,
                        time_limit: 360,
                        ..Options::default()
                    };
                    check(&doc, &o);
                }
            }
        }
    }

    #[test]
    fn step_limit_keeps_the_first_steps() {
        for doc in corpus() {
            let all = Options::default();
            let o = Options { step_limit: 10, ..Options::default() };
            for (n_all, n) in all.counts(&doc).into_iter().zip(o.counts(&doc)) {
                assert_eq!(n, n_all.min(10));
            }
            // A time limit at the step limit's reach shows the same steps.
            if let Some(f) = o.reach(&doc) {
                let t = Options { time_limit: (f * MS_PER_FRAME).div_ceil(1000), ..Options::default() };
                assert!(t.counts(&doc).iter().zip(o.counts(&doc)).all(|(a, b)| *a >= b));
            }
            for orientation in [Orientation::Vertical, Orientation::Horizontal] {
                check(&doc, &Options { orientation, ..o });
            }
        }
    }

    #[test]
    fn single_player_is_centered() {
        let Some(doc) = corpus().into_iter().find(|d| d.is_1v1()) else { return };
        let mut o = Options::default();
        o.visible[0] = false;
        let l = build(&doc, &o, 1084.0, 700.0, 200.0);
        let c = &l.cards[0];
        let left_margin = l.axis - l.band.half;
        let right_margin = 1084.0 - SCROLLBAR_W - (c.x + c.w);
        assert!((left_margin - right_margin).abs() < 2.0);
    }

    #[test]
    fn ordinals_count_the_starting_units() {
        for doc in corpus().into_iter().filter(|d| d.is_1v1()) {
            let ords = ordinals(&doc);
            for (pb, ord) in doc.players.iter().zip(&ords) {
                assert_eq!(pb.events.len(), ord.len());
                let worker = data::worker(pb.player.race);
                // The first worker ordered is the fifth one.
                if let Some(i) = pb.events.iter().position(|e| e.item == Item::Unit(worker) && e.status == Status::Ok) {
                    assert_eq!(ord[i], 5);
                }
                // Research never gets a number, nor orders that did not go
                // through (a lost building keeps its number: it was built).
                for (e, &n) in pb.events.iter().zip(ord) {
                    if matches!(e.item, Item::Tech(_) | Item::Upgrade(_)) || !matches!(e.status, Status::Ok | Status::Lost) {
                        assert_eq!(n, 0);
                    }
                }
            }
        }
    }

    #[test]
    fn origin_lead_is_short() {
        let Some(doc) = corpus().into_iter().find(|d| d.is_1v1()) else { return };
        // Without workers the first card comes well after 0:00, but it still
        // sits right after the origin, behind a compressed lead.
        let l = build(&doc, &Options::default(), 1084.0, 700.0, 200.0);
        let first = l.cards.first().expect("cards");
        assert!(doc.players[first.player].events[first.event].frame > 0);
        assert!(l.breaks.first().is_some_and(|b| b.origin));
        assert!((l.t_of(first) - (TOP + LEAD_V)).abs() < 0.5);
    }
}
