//! Building the layout: lanes, rows and positions of the cards for each view.

use std::collections::HashMap;

use replay::build_order::{BuildOrder, Item, MS_PER_FRAME, Status};
use replay::data;
use replay::ids::UnitType;

use super::{
    ANCHOR, BASE_PX_PER_SEC, Band, Break, CARD_GAP, CARD_H, CARD_MAX_W, CARD_MIN_W, Card, ColumnHead, HEAD_H, Item4, LABEL_H, LABEL_W,
    LANE, LEAD_H, LEAD_V, Layout, MAX_GAP, MAX_LANES, MAX_ROWS, Options, Orientation, PAD, SCROLLBAR_W, Side, TOP, ViewMode,
};

/// Indices of the visible players, in order.
pub(crate) fn visible_players(doc: &BuildOrder, o: &Options) -> Vec<usize> {
    (0..doc.players.len()).filter(|&i| o.visible.get(i).copied().unwrap_or(true)).collect()
}

/// Lays out the build order for a content area of `width` x `height`
/// logical pixels (the scroll bar strip included). `card_w` is the width the
/// card texts need.
pub(crate) fn build(doc: &BuildOrder, o: &Options, width: f32, height: f32, card_w: f32) -> Layout {
    let players = visible_players(doc, o);
    let card_w = card_w.clamp(CARD_MIN_W, CARD_MAX_W);
    // The common view compares two players; with more, the separate view is used.
    if o.mode == ViewMode::Common && (1..=2).contains(&players.len()) {
        build_common(doc, o, &players, width, height, card_w)
    } else {
        build_separate(doc, o, width - SCROLLBAR_W, &players, card_w)
    }
}

/// Number of each item among those of its kind the player has, counting what
/// they start the game with (four workers, a town hall and, for Zerg, an
/// Overlord): the second Gateway is 2, the first Nexus ordered is 2.
///
/// One list per player, one value per event; 0 means no number is shown,
/// because the player only ever has one of that item, the item is a
/// research, or the order was not carried out.
pub(crate) fn ordinals(doc: &BuildOrder) -> Vec<Vec<u16>> {
    doc.players
        .iter()
        .map(|pb| {
            let worker = data::worker(pb.player.race);
            let key = |item: Item| match item {
                Item::Unit(id) | Item::Building(id) => Some(id),
                _ => None,
            };
            let initial = |id: UnitType| -> u16 {
                if id == worker {
                    4
                } else {
                    u16::from(is_own_hall(pb.player.race, id) || (id == UnitType::OVERLORD && pb.player.race == replay::header::Race::Zerg))
                }
            };
            let mut totals: HashMap<UnitType, u16> = HashMap::new();
            for e in pb.events.iter().filter(|e| matches!(e.status, Status::Ok | Status::Lost)) {
                if let Some(id) = key(e.item) {
                    *totals.entry(id).or_insert_with(|| initial(id)) += 1;
                }
            }
            let mut seen: HashMap<UnitType, u16> = HashMap::new();
            let mut scouts = 0;
            pb.events
                .iter()
                .map(|e| match key(e.item) {
                    // Scouts are numbered in order, even a single one.
                    _ if e.item == Item::Scout => {
                        scouts += 1;
                        scouts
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
pub(super) fn is_own_hall(race: replay::header::Race, id: UnitType) -> bool {
    use replay::header::Race;
    matches!((race, id), (Race::Terran, UnitType::COMMAND_CENTER) | (Race::Zerg, UnitType::HATCHERY) | (Race::Protoss, UnitType::NEXUS))
}

/// Gives each item whose duration is shown a lane next to the axis, so bars
/// that overlap in time sit side by side. Returns the lanes and the number of
/// lanes used.
pub(super) fn assign_lanes(doc: &BuildOrder, items: &[Item4]) -> (Vec<Option<usize>>, usize) {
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
            let ends = &mut ends[usize::from(side == Side::Second)];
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
pub(super) fn build_common(doc: &BuildOrder, o: &Options, players: &[usize], width: f32, height: f32, fit_w: f32) -> Layout {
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
        let free = &mut next_free[usize::from(side == Side::Second)][..rows];
        let row = if let Some(r) = free.iter().position(|&v| v <= t) {
            r
        } else {
            let r = (0..rows).min_by(|&a, &b| free[a].total_cmp(&free[b])).unwrap_or(0);
            t = free[r];
            r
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
pub(super) fn build_separate(doc: &BuildOrder, o: &Options, width: f32, players: &[usize], fit_w: f32) -> Layout {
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
