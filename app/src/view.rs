//! Interface drawing: header with the players, toolbar, timeline (common or
//! separate view), hover tooltip and status bar.
//!
//! Everything is in logical pixels, and only what is visible gets drawn.

use rep_core::build_order::{BuildOrder, Event, Item, MS_PER_FRAME, Status, frame_to_ms};
use rep_core::data;
use rep_core::header::Race;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::DirectWrite::IDWriteTextFormat;

use crate::gfx::{Fonts, Gfx, ICON_DRAW, Painter, rect, rgba};
use crate::layout::{self, AXIS_W, CARD_H, Card, Category, Layout, Options, Side, ViewMode};
use crate::strings as s;
use crate::theme::*;

/// Height of the header (title, players and toolbar).
pub const HEADER_H: f32 = 100.0;
/// Height of the status bar.
pub const FOOTER_H: f32 = 28.0;
const TOOLBAR_Y: f32 = 58.0;
const TOOLBAR_H: f32 = 28.0;
/// Width of the scroll bar strip on the right edge.
pub const SCROLLBAR_W: f32 = 12.0;

/// Half a card: each card's moment is marked at its vertical centre.
const MID: f32 = CARD_H / 2.0;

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

// --- Toolbar ------------------------------------------------------------------

/// Card categories the user can toggle.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    Workers,
    Units,
    Buildings,
    Research,
    Cancelled,
}

/// What a toolbar button does.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    View(ViewMode),
    Toggle(Filter),
    /// Cycles through [`TIME_LIMITS`].
    TimeLimit,
    ZoomOut,
    ZoomIn,
    ZoomReset,
    /// Shows or hides a player (index into `BuildOrder::players`).
    Player(usize),
}

/// A positioned toolbar button.
#[derive(Clone, Copy)]
pub struct Button {
    pub r: D2D_RECT_F,
    pub action: Action,
}

/// Time limits the time button cycles through, in game seconds (0 = none).
pub const TIME_LIMITS: [u32; 6] = [0, 240, 360, 480, 600, 900];

/// Button text and keyboard shortcut.
fn label(a: Action, o: &Options, doc: Option<&BuildOrder>) -> (String, &'static str) {
    match a {
        Action::View(ViewMode::Common) => (s::tr().view_common.into(), "V"),
        Action::View(ViewMode::Separate) => (s::tr().view_separate.into(), "V"),
        Action::Toggle(Filter::Workers) => (s::tr().filter_workers.into(), "W"),
        Action::Toggle(Filter::Units) => (s::tr().filter_units.into(), "U"),
        Action::Toggle(Filter::Buildings) => (s::tr().filter_buildings.into(), "B"),
        Action::Toggle(Filter::Research) => (s::tr().filter_research.into(), "R"),
        Action::Toggle(Filter::Cancelled) => (s::tr().filter_cancelled.into(), "C"),
        Action::TimeLimit => (s::time_limit(o.time_limit), "T"),
        Action::ZoomOut => ("−".into(), ""),
        Action::ZoomIn => ("+".into(), ""),
        Action::ZoomReset => (s::zoom(o.zoom), "0"),
        Action::Player(i) => {
            let name = doc.and_then(|d| d.players.get(i)).map_or(String::new(), |p| p.player.name.clone());
            (name, "")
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
        Action::Toggle(Filter::Workers) => o.workers,
        Action::Toggle(Filter::Units) => o.units,
        Action::Toggle(Filter::Buildings) => o.buildings,
        Action::Toggle(Filter::Research) => o.research,
        Action::Toggle(Filter::Cancelled) => o.cancelled,
        Action::TimeLimit => o.time_limit != 0,
        Action::Player(i) => o.visible.get(i).copied().unwrap_or(true),
        _ => false,
    }
}

/// Positions the buttons for the window width.
///
/// It runs when the window size or the replay changes, not on every frame.
pub fn toolbar(g: &Gfx, doc: Option<&BuildOrder>, o: &Options, width: f32) -> Vec<Button> {
    let mut out = Vec::new();
    let Some(doc) = doc else { return out };
    let f = &g.fonts;
    let y0 = TOOLBAR_Y;
    let y1 = y0 + TOOLBAR_H;
    let mut x = layout::PAD;
    let mut push = |a: Action, w: f32, x: &mut f32, gap: f32| {
        out.push(Button { r: rect(*x, y0, *x + w, y1), action: a });
        *x += w + gap;
    };
    // Width of a chip: its text plus, if any, the shortcut key.
    let chip = |a: Action| {
        let (text, key) = label(a, o, Some(doc));
        g.measure(&text, &f.body) + if key.is_empty() { 20.0 } else { g.measure(key, &f.small) + 30.0 }
    };
    // View (segmented control).
    for (i, m) in [ViewMode::Common, ViewMode::Separate].into_iter().enumerate() {
        let a = Action::View(m);
        push(a, chip(a), &mut x, if i == 0 { 0.0 } else { 16.0 });
    }
    for flt in [Filter::Workers, Filter::Units, Filter::Buildings, Filter::Research, Filter::Cancelled] {
        let a = Action::Toggle(flt);
        push(a, chip(a), &mut x, 6.0);
    }
    x += 10.0;
    // Fixed width (the widest of its labels in the active language), so the
    // button does not jump when the limit changes.
    let limit_w = TIME_LIMITS.iter().map(|&t| g.measure(&s::time_limit(t), &f.body)).fold(0.0, f32::max);
    push(Action::TimeLimit, limit_w + g.measure("T", &f.small) + 30.0, &mut x, 6.0);

    // Zoom, on the right.
    let zw = 28.0;
    let pw = 64.0;
    let mut zx = (width - layout::PAD - zw * 2.0 - pw).max(x + 10.0);
    push(Action::ZoomOut, zw, &mut zx, 0.0);
    push(Action::ZoomReset, pw, &mut zx, 0.0);
    push(Action::ZoomIn, zw, &mut zx, 0.0);

    // Players, on the title row, right-aligned.
    let mut px = width - layout::PAD;
    for i in (0..doc.players.len().min(8)).rev() {
        let a = Action::Player(i);
        let (name, _) = label(a, o, Some(doc));
        let race = race_name(doc.players[i].player.race);
        let w = (g.measure(&name, &f.bold) + g.measure(race, &f.small) + 44.0).min(220.0);
        px -= w;
        out.push(Button { r: rect(px, 14.0, px + w, 42.0), action: a });
        px -= 8.0;
    }
    out
}

// --- View state and hit testing -----------------------------------------------

/// What is under the pointer.
#[derive(Clone, Copy, PartialEq)]
pub enum Hover {
    None,
    /// Index into `Layout::cards`.
    Card(usize),
    /// Index into the toolbar buttons.
    Button(usize),
    Scrollbar,
}

/// Everything [`paint`] needs for one frame.
pub struct ViewState<'a> {
    pub doc: Option<&'a BuildOrder>,
    pub layout: &'a Layout,
    pub options: &'a Options,
    pub buttons: &'a [Button],
    pub file_name: &'a str,
    pub error: Option<&'a str>,
    /// Scroll offset of the timeline, in logical pixels.
    pub scroll: f32,
    pub hover: Hover,
    /// The scroll bar thumb is being dragged.
    pub dragging: bool,
    /// Pointer position, in logical window coordinates.
    pub mouse: (f32, f32),
    pub status_left: &'a str,
    pub status_right: &'a str,
}

/// Height of the scrollable timeline area for a window height.
pub fn viewport_height(height: f32) -> f32 {
    (height - HEADER_H - FOOTER_H).max(0.0)
}

/// Rectangle of the scroll bar thumb, if the content needs scrolling.
pub fn scroll_thumb(content_h: f32, scroll: f32, width: f32, height: f32) -> Option<D2D_RECT_F> {
    let view = viewport_height(height);
    if content_h <= view + 0.5 {
        return None;
    }
    let track = view - 8.0;
    let h = (track * view / content_h).max(32.0);
    let y = HEADER_H + 4.0 + (track - h) * scroll / (content_h - view);
    Some(rect(width - SCROLLBAR_W + 3.0, y, width - 3.0, y + h))
}

/// Card under the pointer (window coordinates).
pub fn card_at(l: &Layout, scroll: f32, x: f32, y: f32, height: f32) -> Option<usize> {
    if y < HEADER_H || y > height - FOOTER_H {
        return None;
    }
    let cy = y - HEADER_H + scroll;
    l.cards.iter().position(|c| x >= c.x && x <= c.x + c.w && cy >= c.y && cy <= c.y + CARD_H)
}

// --- Painting -----------------------------------------------------------------

/// Draws a whole frame.
pub fn paint(p: &Painter, g: &Gfx, v: &ViewState, width: f32, height: f32) {
    let f = &g.fonts;
    let body_top = HEADER_H;
    let body_bottom = height - FOOTER_H;

    if let Some(doc) = v.doc {
        p.clip(rect(0.0, body_top, width, body_bottom));
        let common = v.layout.mode == ViewMode::Common;
        if common {
            paint_axis(p, f, doc, v, body_top, body_bottom);
        }
        paint_heads(p, f, doc, v, body_top);
        paint_cards(p, f, doc, v, body_top, body_bottom);
        // Time marks go on top of the card connectors.
        if common {
            paint_ticks(p, f, v, body_top, body_bottom);
        }
        if v.layout.cards.is_empty() {
            let msg = if doc.players.iter().all(|pb| pb.events.is_empty()) { s::tr().no_orders } else { s::tr().nothing_filtered };
            p.text(msg, &f.small_center, rect(0.0, body_top + 100.0, width, body_top + 130.0), rgba(MUTED, 1.0));
        }
        p.unclip();
        if let Some(t) = scroll_thumb(v.layout.height, v.scroll, width, height) {
            let strong = v.dragging || v.hover == Hover::Scrollbar;
            p.fill_round(t, 3.0, rgba(if strong { MUTED } else { BORDER }, 1.0));
        }
    } else {
        paint_empty(p, f, v, width, body_top, body_bottom);
    }

    paint_header(p, g, v, width);

    // Status bar.
    p.fill(rect(0.0, body_bottom, width, height), rgba(PANEL, 1.0));
    p.fill(rect(0.0, body_bottom, width, body_bottom + 1.0), rgba(BORDER, 1.0));
    p.text(v.status_left, &f.small, rect(layout::PAD, body_bottom, width * 0.7, height), rgba(FAINT, 1.0));
    p.text(v.status_right, &f.small_right, rect(width * 0.5, body_bottom, width - layout::PAD, height), rgba(FAINT, 1.0));

    // The tooltip goes on top of everything.
    if let (Some(doc), Hover::Card(i)) = (v.doc, v.hover)
        && !v.dragging
    {
        paint_tooltip(p, g, doc, &v.layout.cards[i], v.mouse, width, height);
    }
}

/// Empty state: invitation to drop a replay, and the last error if any.
fn paint_empty(p: &Painter, f: &Fonts, v: &ViewState, width: f32, top: f32, bottom: f32) {
    let cx = width / 2.0;
    let cy = (top + bottom) / 2.0;
    let r = rect(cx - 220.0, cy - 70.0, cx + 220.0, cy + 70.0);
    p.fill_round(r, 14.0, rgba(PANEL, 1.0));
    p.stroke_round(r, 14.0, rgba(BORDER, 1.0), 1.0);
    p.text(s::tr().drop_title, &f.title_center, rect(r.left, cy - 40.0, r.right, cy - 6.0), rgba(TEXT, 1.0));
    p.text(s::tr().drop_hint, &f.small_center, rect(r.left, cy + 4.0, r.right, cy + 24.0), rgba(MUTED, 1.0));
    if let Some(err) = v.error {
        p.text(err, &f.small_center, rect(20.0, r.bottom + 16.0, width - 20.0, r.bottom + 40.0), rgba(DANGER, 1.0));
    }
}

/// Header: title, file name, player chips and toolbar.
fn paint_header(p: &Painter, g: &Gfx, v: &ViewState, width: f32) {
    let f = &g.fonts;
    p.fill(rect(0.0, 0.0, width, HEADER_H), rgba(PANEL, 1.0));
    p.fill(rect(0.0, HEADER_H - 1.0, width, HEADER_H), rgba(BORDER, 1.0));
    let Some(doc) = v.doc else {
        p.text(s::APP_NAME, &f.title, rect(layout::PAD, 12.0, width - layout::PAD, 44.0), rgba(TEXT, 1.0));
        return;
    };
    // Title: map · length · matchup; the file name below it.
    let players_left = v.buttons.iter().filter(|b| matches!(b.action, Action::Player(_))).map(|b| b.r.left).fold(width, f32::min);
    let matchup = doc.players.iter().map(|p| p.player.race.letter().to_string()).collect::<Vec<_>>().join("v");
    let title = format!("{}   ·   {}   ·   {}", doc.header.map_name, clock(doc.header.frames), matchup);
    let tr = players_left - 16.0;
    p.text(&title, &f.title, rect(layout::PAD, 8.0, tr, 34.0), rgba(TEXT, 1.0));
    p.text(v.file_name, &f.small, rect(layout::PAD, 34.0, tr, 50.0), rgba(FAINT, 1.0));

    for (i, b) in v.buttons.iter().enumerate() {
        let hovered = v.hover == Hover::Button(i);
        let on = active(b.action, v.options, v.layout.mode);
        let (text, key) = label(b.action, v.options, Some(doc));
        let r = b.r;
        let inset = rect(r.left + 0.5, r.top + 0.5, r.right - 0.5, r.bottom - 0.5);
        if let Action::Player(pi) = b.action {
            // Player chip: colour dot, name and race; dimmed when hidden.
            let pb = &doc.players[pi];
            let color = player_color(pb.player.color);
            let alpha = if on { 1.0 } else { 0.4 };
            p.fill_round(r, 14.0, rgba(if hovered { CARD_HOVER } else { CARD }, 1.0));
            if on {
                p.stroke_round(inset, 14.0, rgba(color, 0.55), 1.0);
            }
            p.circle(r.left + 15.0, (r.top + r.bottom) / 2.0, 4.5, rgba(color, alpha));
            let race = race_name(pb.player.race);
            let rw = g.measure(race, &f.small);
            p.text(&text, &f.bold, rect(r.left + 26.0, r.top, r.right - rw - 16.0, r.bottom), rgba(TEXT, alpha));
            p.text(race, &f.small_right, rect(r.right - rw - 12.0, r.top, r.right - 12.0, r.bottom), rgba(MUTED, alpha));
            continue;
        }
        let segmented = matches!(b.action, Action::View(_));
        let zoom = matches!(b.action, Action::ZoomIn | Action::ZoomOut | Action::ZoomReset);
        let radius = if segmented || zoom { 6.0 } else { 14.0 };
        let bg =
            if on && !zoom { rgba(ACCENT, if hovered { 0.28 } else { 0.18 }) } else { rgba(if hovered { CARD_HOVER } else { CARD }, 1.0) };
        p.fill_round(r, radius, bg);
        if on && !zoom {
            p.stroke_round(inset, radius, rgba(ACCENT, 0.5), 1.0);
        }
        let color = if on { TEXT } else { MUTED };
        if key.is_empty() || zoom {
            p.text(&text, &f.small_center, r, rgba(color, 1.0));
        } else {
            let kw = g.measure(key, &f.small);
            p.text(&text, &f.body, rect(r.left + 12.0, r.top, r.right - kw - 14.0, r.bottom), rgba(color, 1.0));
            p.text(key, &f.small_right, rect(r.right - kw - 12.0, r.top, r.right - 10.0, r.bottom), rgba(FAINT, 1.0));
        }
    }
}

/// Central axis of the common view: the line, compressed spans and leave markers.
fn paint_axis(p: &Painter, f: &Fonts, doc: &BuildOrder, v: &ViewState, top: f32, bottom: f32) {
    let l = v.layout;
    let (Some(first), Some(last)) = (l.knots.first(), l.knots.last()) else { return };
    let off = top - v.scroll + MID;
    let x = l.axis_x;
    p.line(x, (first.1 + off).max(top), x, (last.1 + off).min(bottom), rgba(BORDER, 1.0), 2.0);

    // Compressed spans: a dashed gap in the line labelled with the skipped time.
    for b in &l.breaks {
        let (y0, y1) = (b.y0 + off, b.y1 + off);
        if y1 < top || y0 > bottom {
            continue;
        }
        p.fill(rect(x - 3.0, y0, x + 3.0, y1), rgba(BG, 1.0));
        for k in 0..((y1 - y0) / 6.0) as i32 {
            let yy = y0 + 3.0 + k as f32 * 6.0;
            p.line(x - 1.0, yy, x + 1.0, yy + 2.0, rgba(BORDER, 1.0), 1.5);
        }
        let label = format!("+{}:{:02}", b.seconds / 60, b.seconds % 60);
        let mid = (y0 + y1) / 2.0;
        p.text(&label, &f.mono_center, rect(x - AXIS_W / 2.0, mid - 8.0, x + AXIS_W / 2.0, mid + 8.0), rgba(FAINT, 1.0));
    }

    paint_leaves(p, f, doc, v, top, bottom);
}

/// Time marks on the axis. The step adapts to the zoom and marks never overlap.
fn paint_ticks(p: &Painter, f: &Fonts, v: &ViewState, top: f32, bottom: f32) {
    let l = v.layout;
    let Some(last) = l.knots.last() else { return };
    let off = top - v.scroll + MID;
    let x = l.axis_x;
    let step = if v.options.zoom >= 2.5 {
        30
    } else if v.options.zoom >= 0.6 {
        60
    } else {
        120
    };
    let end_s = (frame_to_ms(last.0) / 1000) as u32;
    let mut prev = f32::MIN;
    let mut s = 0;
    while s <= end_s {
        let frame = s * 1000 / MS_PER_FRAME;
        if let Some(y) = l.y_of_frame(frame) {
            let y = y + off;
            let inside_break = l.breaks.iter().any(|b| y > b.y0 + off - 8.0 && y < b.y1 + off + 8.0);
            let spaced = y - prev >= 26.0 && !inside_break;
            if spaced && y > top - 10.0 && y < bottom + 10.0 {
                let r = rect(x - 22.0, y - 9.0, x + 22.0, y + 9.0);
                p.fill_round(r, 9.0, rgba(BG, 1.0));
                p.stroke_round(r, 9.0, rgba(BORDER, 1.0), 1.0);
                p.text(&format!("{}:{:02}", s / 60, s % 60), &f.mono_center, r, rgba(MUTED, 1.0));
            }
            if spaced {
                prev = y;
            }
        }
        s += step;
    }
}

/// Marks the moment each player left the game, if it falls on the axis.
fn paint_leaves(p: &Painter, f: &Fonts, doc: &BuildOrder, v: &ViewState, top: f32, bottom: f32) {
    let l = v.layout;
    let off = top - v.scroll + MID;
    let x = l.axis_x;
    for c in &l.heads {
        let pb = &doc.players[c.player];
        if let Some(lf) = pb.left_frame
            && let Some(y) = l.y_of_frame(lf)
        {
            let y = y + off;
            if y > top && y < bottom {
                let color = player_color(pb.player.color);
                let (x0, x1) = if c.align_right { (c.x + c.w - 120.0, x - AXIS_W / 2.0) } else { (x + AXIS_W / 2.0, c.x + 120.0) };
                p.line(x0, y, x1, y, rgba(color, 0.6), 1.0);
                let r = if c.align_right {
                    rect(x0 - 140.0, y - 10.0, x0 - 6.0, y + 10.0)
                } else {
                    rect(x1 + 6.0, y - 10.0, x1 + 140.0, y + 10.0)
                };
                let fmt = if c.align_right { &f.small_right } else { &f.small };
                p.text(&s::player_left(&clock(lf)), fmt, r, rgba(color, 0.9));
            }
        }
    }
}

/// Player names above their columns.
fn paint_heads(p: &Painter, f: &Fonts, doc: &BuildOrder, v: &ViewState, top: f32) {
    let y = top - v.scroll + layout::TOP - 28.0;
    for h in &v.layout.heads {
        let pb = &doc.players[h.player];
        let color = player_color(pb.player.color);
        let text = format!("{}  ·  {}", pb.player.name, race_name(pb.player.race));
        let fmt = if h.align_right { &f.bold_right } else { &f.bold };
        p.text(&text, fmt, rect(h.x + 2.0, y, h.x + h.w - 2.0, y + 22.0), rgba(color, 1.0));
    }
}

/// Visible cards and, in the common view, their connectors to the axis.
fn paint_cards(p: &Painter, f: &Fonts, doc: &BuildOrder, v: &ViewState, top: f32, bottom: f32) {
    let off = top - v.scroll;
    let common = v.layout.mode == ViewMode::Common;
    for (i, c) in v.layout.cards.iter().enumerate() {
        let y = c.y + off;
        if y + CARD_H < top || y > bottom {
            continue;
        }
        let pb = &doc.players[c.player];
        let e = &pb.events[c.event];
        let cat = layout::category(e, data::worker(pb.player.race));
        let hovered = v.hover == Hover::Card(i);
        paint_card(p, f, e, cat, c, y, hovered);
        if common {
            let cy = y + MID;
            let ax = v.layout.axis_x;
            let color = card_color(e.item, cat);
            let (x0, x1) = if c.side == Side::Left { (c.x + c.w, ax - 5.0) } else { (ax + 5.0, c.x) };
            p.line(x0, cy, x1, cy, rgba(BORDER, 1.0), 1.0);
            p.circle(ax, cy, if hovered { 4.5 } else { 3.5 }, rgba(color, 1.0));
        }
    }
}

/// One card: background, colour stripe, icon, name and detail line.
fn paint_card(p: &Painter, f: &Fonts, e: &Event, cat: Category, c: &Card, y: f32, hovered: bool) {
    let r = rect(c.x, y, c.x + c.w, y + CARD_H);
    let ok = e.status == Status::Ok;
    let alpha = if ok { 1.0 } else { 0.5 };
    let color = if ok { card_color(e.item, cat) } else { DANGER };
    p.fill_round(r, 8.0, rgba(if hovered { CARD_HOVER } else { CARD }, 1.0));
    if hovered {
        p.stroke_round(rect(r.left + 0.5, r.top + 0.5, r.right - 0.5, r.bottom - 0.5), 8.0, rgba(color, 0.6), 1.0);
    }
    // Cards on the left side are mirrored, so the icon sits next to the axis.
    let mirrored = c.side == Side::Left;
    let (stripe, icon_x) = if mirrored { (c.x + c.w - 4.0, c.x + c.w - 44.0) } else { (c.x + 1.0, c.x + 12.0) };
    p.fill_round(rect(stripe, y + 10.0, stripe + 3.0, y + CARD_H - 10.0), 1.5, rgba(color, alpha));
    if !p.icon(e.item, rect(icon_x, y + 6.0, icon_x + ICON_DRAW, y + 6.0 + ICON_DRAW), alpha) {
        // No icon: a tinted placeholder square.
        p.fill_round(rect(icon_x + 4.0, y + 10.0, icon_x + 28.0, y + 34.0), 6.0, rgba(color, 0.25 * alpha));
    }
    let t = card_text(f, e, c);
    p.text(&t.name, t.name_format, rect(t.x0, y + NAME_Y.0, t.x1, y + NAME_Y.1), rgba(TEXT, alpha));
    p.text(&t.detail, t.detail_format, rect(t.x0, y + DETAIL_Y.0, t.x1, y + DETAIL_Y.1), rgba(MUTED, alpha));
}

/// Vertical bands of the two text lines inside a card.
const NAME_Y: (f32, f32) = (5.0, 24.0);
const DETAIL_Y: (f32, f32) = (23.0, 40.0);

/// Texts of a card and the horizontal band they occupy.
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
    let name = if e.level > 0 { format!("{} {}", e.name(), e.level) } else { e.name().to_owned() };
    let time = clock(e.frame);
    let detail = if e.status != Status::Ok {
        s::card_cancelled(&time)
    } else if c.w < 250.0 {
        // Narrow columns (many players or a small window): short form.
        s::card_detail_short(&time, e.supply(), e.supply_cap())
    } else {
        s::card_detail(&time, e.supply(), e.supply_cap())
    };
    let mirrored = c.side == Side::Left;
    let (x0, x1) = if mirrored { (c.x + 12.0, c.x + c.w - 52.0) } else { (c.x + 52.0, c.x + c.w - 12.0) };
    let (name_format, detail_format) = if mirrored { (&f.bold_right, &f.small_right) } else { (&f.bold, &f.small) };
    CardText { name, detail, name_format, detail_format, x0, x1 }
}

/// Lays out the texts of the cards in advance.
///
/// This runs when a replay opens or the filters, zoom or size change, so no
/// frame has to do it while scrolling and new cards never cause a stutter.
/// `range` limits the cards by content height (`None` = all of them).
pub fn prewarm(g: &Gfx, doc: &BuildOrder, l: &Layout, range: Option<(f32, f32)>) {
    for c in &l.cards {
        if let Some((y0, y1)) = range
            && (c.y + CARD_H < y0 || c.y > y1)
        {
            continue;
        }
        let t = card_text(&g.fonts, &doc.players[c.player].events[c.event], c);
        g.prewarm(&t.name, t.name_format, t.x1 - t.x0, NAME_Y.1 - NAME_Y.0);
        g.prewarm(&t.detail, t.detail_format, t.x1 - t.x0, DETAIL_Y.1 - DETAIL_Y.0);
    }
}

/// Detail panel of the card under the pointer.
fn paint_tooltip(p: &Painter, g: &Gfx, doc: &BuildOrder, c: &Card, mouse: (f32, f32), width: f32, height: f32) {
    let f = &g.fonts;
    let pb = &doc.players[c.player];
    let e = &pb.events[c.event];
    let name = if e.level > 0 { s::upgrade_level(e.name(), e.level) } else { e.name().to_owned() };

    let mut lines: Vec<(&str, String)> = Vec::new();
    lines.push((s::tr().tip_order, s::order_time(&clock(e.frame), e.frame)));
    if e.status == Status::Ok && e.done_frame > e.frame {
        lines.push((s::tr().tip_done, s::done_time(&clock(e.done_frame))));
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
        // Research costs as much gas as minerals.
        let cost = d.cost_at(e.level);
        lines.push((s::tr().tip_cost, s::cost(cost, cost)));
    }
    lines.push((s::tr().tip_source, s::source(e.source).into()));
    if e.status == Status::Cancelled {
        lines.push((s::tr().tip_status, s::tr().tip_cancelled.into()));
    }
    lines.push((s::tr().tip_player, pb.player.name.clone()));

    // Size and position: next to the pointer, flipped to stay inside the window.
    let key_w = lines.iter().map(|(k, _)| g.measure(k, &f.small)).fold(0.0, f32::max);
    let val_w = lines.iter().map(|(_, v)| g.measure(v, &f.small)).fold(0.0, f32::max);
    let w = (key_w + val_w + 44.0).max(g.measure(&name, &f.bold) + 28.0).min(380.0);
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
    p.fill_round(rect(x + 14.0, y + 14.0, x + 17.0, y + 30.0), 1.5, rgba(card_color(e.item, cat), 1.0));
    p.text(&name, &f.bold, rect(x + 24.0, y + 10.0, x + w - 12.0, y + 34.0), rgba(TEXT, 1.0));
    let mut ly = y + 38.0;
    for (k, val) in &lines {
        p.text(k, &f.small, rect(x + 14.0, ly, x + 14.0 + key_w, ly + 18.0), rgba(FAINT, 1.0));
        p.text(val, &f.small, rect(x + 28.0 + key_w, ly, x + w - 12.0, ly + 18.0), rgba(TEXT, 1.0));
        ly += 18.0;
    }
}
