//! The cards of the orders, and the tooltip over them.

use replay::build_order::{BuildOrder, Event, Item, Status};
use replay::data;
use replay::ids::UnitType;
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_COLOR_F};
use windows::Win32::Graphics::DirectWrite::IDWriteTextFormat;

use crate::platform::gfx::{Fonts, Gfx, ICON_DRAW, Painter, rect, rgba};
use crate::strings as s;
use crate::ui::layout::{self, Card, Category, LABEL_H, Layout, Options, ViewMode};
use crate::ui::theme::{ACCENT, BG, BORDER, CARD, CARD_HOVER, DANGER, FAINT, MUTED, RESEARCH_YELLOW, SHADOW, TEXT, TOOLTIP, card_color};

use super::header::glyph;
use super::timeline::{MomentLabel, MomentWidths, paint_marks, paint_variation_start, visible_cards};
use super::{FOOTER_H, Geo, HEADER_H, Hover, ViewState, centered, clock, pcolor};

/// Visible cards.
pub(super) fn paint_cards(p: &Painter, g: &Gfx, doc: &BuildOrder, v: &ViewState, geo: Geo, span: (f32, f32)) {
    // Step numbers count the cards shown: with workers hidden there are
    // fewer steps, and the numbers follow.
    let mut numbers: Vec<Vec<(usize, usize)>> = vec![Vec::new(); doc.players.len()];
    for c in &v.layout.cards {
        if let Some(n) = numbers.get_mut(c.player) {
            n.push((c.event, 0));
        }
    }
    for n in &mut numbers {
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

/// A research or upgrade icon as the game shows it: yellow, inside its button.
pub(crate) fn research_icon(p: &Painter, item: Item, r: D2D_RECT_F, alpha: f32) -> bool {
    let k = (r.right - r.left) * 0.12;
    p.icon_tinted(item, rect(r.left + k, r.top + k, r.right - k, r.bottom - k), RESEARCH_YELLOW, alpha)
}

/// An item's picture: a unit's or building's sprite in a player's colour,
/// research in the console's yellow, the command icon otherwise.
pub(crate) fn item_image(p: &Painter, item: Item, r: D2D_RECT_F, color: u32, alpha: f32) -> bool {
    match item {
        Item::Tech(_) | Item::Upgrade(_) => research_icon(p, item, r, alpha),
        _ => p.sprite(item, r, color, alpha) || p.icon(item, r, alpha),
    }
}

/// One card: background, player outline and stripe, icon with its number,
/// kind shape, name and detail line.
pub(super) fn paint_card(
    p: &Painter,
    g: &Gfx,
    (e, cat, n): (&Event, Category, u16),
    c: &Card,
    (x, y): (f32, f32),
    (color, hovered): (u32, bool),
) {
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
    let n = if matches!(e.item, Item::Upgrade(_)) && e.level > 0 { u16::from(e.level) } else { n };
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
pub(super) fn paint_scout(
    p: &Painter,
    g: &Gfx,
    (e, n): (&Event, u16),
    c: &Card,
    (x, y): (f32, f32),
    (color, hovered): (u32, bool),
    worker: UnitType,
) {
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
pub(super) fn dashed_round(p: &Painter, r: D2D_RECT_F, k: f32, color: D2D1_COLOR_F) {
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
pub(super) const CARD_TEXT_START: f32 = 52.0;

pub(super) const CARD_TEXT_END: f32 = 24.0;

/// Second line of a card: time and supply, or that the order was cancelled.
pub(super) fn card_detail(e: &Event) -> String {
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
pub(crate) fn card_width(g: &Gfx, doc: &BuildOrder, o: &Options) -> f32 {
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
pub(super) const NAME_Y: (f32, f32) = (5.0, 24.0);

pub(super) const DETAIL_Y: (f32, f32) = (23.0, 40.0);

/// Texts of a card and the horizontal band they occupy, relative to the card.
pub(super) struct CardText<'f> {
    name: String,
    detail: String,
    name_format: &'f IDWriteTextFormat,
    detail_format: &'f IDWriteTextFormat,
    x0: f32,
    x1: f32,
}

/// Builds the texts of a card. Shared by painting and prewarming, so both
/// produce identical cache keys.
pub(super) fn card_text<'f>(f: &'f Fonts, e: &Event, c: &Card) -> CardText<'f> {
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
pub(crate) fn prewarm(g: &Gfx, doc: &BuildOrder, l: &Layout, range: Option<(f32, f32)>) {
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
            let MomentWidths { time: tw, frame: fw, .. } = label.widths(cw);
            g.prewarm(&label.time, &g.fonts.mono, tw, LABEL_H);
            g.prewarm(&label.frame, &g.fonts.mono, fw, LABEL_H);
        }
    }
}

/// Detail panel of the card under the pointer.
pub(super) fn paint_tooltip(p: &Painter, g: &Gfx, doc: &BuildOrder, c: &Card, mouse: (f32, f32), width: f32, height: f32) {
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
        lines.push((s::tr().tip_duration, format!("{:.1} s ({frames})", f64::from(frames) * 0.042)));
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
        Item::Tech(id) => data::tech(id).map(|d| s::cost(d.cost, d.cost)),
        Item::Upgrade(id) => data::upgrade(id).map(|d| s::cost(d.cost_at(e.level), d.gas_at(e.level))),
        _ => None,
    };
    if let Some(cost) = research {
        lines.push((s::tr().tip_cost, cost));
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
