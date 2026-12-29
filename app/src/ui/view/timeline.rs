//! The timeline: axis, minute marks, durations, connectors and moments.

use replay::build_order::{BuildOrder, Item, Source, Status, frame_to_ms};
use replay::data;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

use crate::platform::gfx::{Fonts, Gfx, Painter, rect, rgba};
use crate::strings as s;
use crate::ui::layout::{self, ANCHOR, Card, LABEL_H, LANE, Layout, Side, ViewMode};
use crate::ui::theme::{ACCENT, BG, BORDER, DANGER, FAINT, MUTED, SHADOW, TEXT, TOOLTIP, WHITE, card_color};

use super::header::pill;
use super::{
    BADGE, Branch, FOOTER_H, Geo, HEADER_H, Hover, PILL_H, PILL_W, STEP_NO_W, ViewState, branch_rects, centered, clock, frame_of_second,
    pcolor, view_origin,
};

/// The variation badges: a big number in the variation's colour.
pub(super) fn paint_branches(p: &Painter, g: &Gfx, v: &ViewState) {
    let f = &g.fonts;
    for (i, (b, r)) in v.branches.iter().zip(branch_rects(v.layout, v.scroll, v.branches)).enumerate() {
        let Some(r) = r else { continue };
        let hovered = v.hover == Hover::Branch(i);
        p.fill_round(r, BADGE / 2.0, rgba(b.color, if hovered { 1.0 } else { 0.85 }));
        p.stroke_round(rect(r.left - 1.5, r.top - 1.5, r.right + 1.5, r.bottom + 1.5), BADGE / 2.0 + 1.5, rgba(BG, 1.0), 1.5);
        centered(p, g, &b.number, &f.title, rect(r.left, r.top - 2.0, r.right, r.bottom), rgba(WHITE, 1.0));
    }
}

/// Preview of a variation: its name, what is seen and its first steps.
pub(super) fn paint_preview(p: &Painter, g: &Gfx, b: &Branch, mouse: (f32, f32), width: f32, height: f32) {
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
    centered(p, g, &b.number, &f.bold, rect(x + 12.0, y + 12.0, x + 32.0, y + 32.0), rgba(WHITE, 1.0));
    p.text(&b.title, &f.bold, rect(x + 40.0, y + 10.0, x + w - 12.0, y + 34.0), rgba(TEXT, 1.0));
    let mut ly = y + 40.0;
    for (i, l) in lines.iter().enumerate() {
        let color = if i == 0 && !b.seen.is_empty() { b.color } else { TEXT };
        p.text(l, &f.small, rect(x + 14.0, ly, x + w - 12.0, ly + 18.0), rgba(color, 1.0));
        ly += 18.0;
    }
    p.text(&more, &f.small, rect(x + 14.0, ly + 4.0, x + w - 12.0, ly + 22.0), rgba(FAINT, 1.0));
}

/// Dashed line across the content at every minute.
pub(super) fn paint_minute_lines(p: &Painter, v: &ViewState, geo: Geo, (lo, hi): (f32, f32)) {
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
pub(super) fn in_break(l: &Layout, t: f32) -> bool {
    l.breaks.iter().any(|b| t > b.t0 - 6.0 && t < b.t1 + 6.0)
}

/// The axis of the common view: the line from the origin to the end, with
/// compressed spans dashed.
pub(super) fn paint_axis(p: &Painter, f: &Fonts, v: &ViewState, geo: Geo) {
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
            pill(p, f, geo.pt(f32::midpoint(b0, b1), a), &text, rgba(BORDER, 1.0), rgba(BG, 1.0), rgba(FAINT, 1.0));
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
pub(super) fn paint_time_marks(p: &Painter, f: &Fonts, v: &ViewState, geo: Geo, (lo, hi): (f32, f32)) {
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
pub(super) fn visible_cards(l: &Layout, (lo, hi): (f32, f32)) -> impl Iterator<Item = (usize, &Card)> {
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
pub(super) fn paint_durations(p: &Painter, g: &Gfx, doc: &BuildOrder, v: &ViewState, geo: Geo, (lo, hi): (f32, f32)) {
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
pub(super) fn cross(p: &Painter, (x, y): (f32, f32), r: f32, color: D2D1_COLOR_F) {
    p.circle(x, y, r + 2.0, rgba(BG, 1.0));
    p.line(x - r * 0.75, y - r * 0.75, x + r * 0.75, y + r * 0.75, color, 1.8);
    p.line(x - r * 0.75, y + r * 0.75, x + r * 0.75, y - r * 0.75, color, 1.8);
}

/// Lines from each card to its moment on the axis.
pub(super) fn paint_connectors(p: &Painter, doc: &BuildOrder, v: &ViewState, geo: Geo, span: (f32, f32)) {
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

/// Widths of a [`MomentLabel`].
pub(super) struct MomentWidths {
    pub(super) time: f32,
    pub(super) frame: f32,
    pub(super) total: f32,
}

/// Exact moment labels: game time and frame of an order.
pub(super) struct MomentLabel {
    pub(super) time: String,
    pub(super) frame: String,
}

impl MomentLabel {
    pub(super) fn new(frame: u32) -> Self {
        let (time, frame) = s::exact_time(&clock(frame), frame);
        Self { time, frame }
    }

    /// Width of each part and of the whole, for a character width `cw`.
    pub(super) fn widths(&self, cw: f32) -> MomentWidths {
        let time = self.time.chars().count() as f32 * cw + 2.0;
        let frame = self.frame.chars().count() as f32 * cw + 2.0;
        MomentWidths { time, frame, total: time + cw + frame }
    }
}

/// A dot on the axis for each order, with its exact moment beside it.
pub(super) fn paint_moments(p: &Painter, g: &Gfx, doc: &BuildOrder, v: &ViewState, geo: Geo, span: (f32, f32)) {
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
        let MomentWidths { time: tw, frame: fw, total } = label.widths(cw);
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
pub(super) fn paint_leaves(p: &Painter, f: &Fonts, doc: &BuildOrder, v: &ViewState, geo: Geo) {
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
pub(super) fn paint_heads(p: &Painter, f: &Fonts, doc: &BuildOrder, v: &ViewState, geo: Geo) {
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

/// The moment the map shows, as a line across the common view.
pub(crate) fn paint_moment(p: &Painter, l: &Layout, scroll: f32, frame: u32, (width, height): (f32, f32)) {
    if l.mode != ViewMode::Common {
        return;
    }
    let last = l.knots.last().map(|&(f, _)| f).unwrap_or_default();
    let Some(t) = l.t_of_frame(frame.min(last)) else { return };
    let at = t + ANCHOR - scroll + view_origin(l);
    let color = rgba(ACCENT, 0.75);
    if l.horizontal {
        if at > 0.0 && at < width {
            p.line(at, HEADER_H, at, height, color, 1.5);
        }
    } else if at > HEADER_H && at < height {
        p.line(0.0, at, width, at, color, 1.5);
    }
}

/// Where a dragged step would go: a line across its side of the timeline,
/// with the time, red when the tech tree does not allow it.
pub(super) fn paint_drop(p: &Painter, g: &Gfx, v: &ViewState, geo: Geo) {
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

/// Where a variation's own steps begin: a line from the axis to its first
/// own card, with the variation's full name.
pub(super) fn paint_variation_start(p: &Painter, g: &Gfx, doc: &BuildOrder, l: &Layout, geo: Geo) {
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
pub(super) fn paint_marks(p: &Painter, g: &Gfx, doc: &BuildOrder, v: &ViewState, c: &Card, (x, y): (f32, f32)) {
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
