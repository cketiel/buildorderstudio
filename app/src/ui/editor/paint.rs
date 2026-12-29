//! Drawing the panel.

use replay::build_order::Item;
use replay::tech::Availability;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

use crate::platform::gfx::{Gfx, Painter, rect, rgba};
use crate::strings as s;
use crate::ui::theme::{ACCENT, BG, BORDER, CARD, CARD_HOVER, DANGER, FAINT, MUTED, PANEL, TEXT, WARNING};
use crate::ui::view::PlayerLabel;
use buildorder::bo::{self, BoFile};

use super::keys::{choice_label, field_choices};
use super::{
    CARD_ICON, CARD_LABEL_W, Credit, Editor, FACT_H, Field, HelpLine, HelpRow, Hit, InfoRow, LABEL_W, MapLineKind, Note, PAD,
    PaletteContext, ROW_H, Rects, STATUS_H, SidePlayer, StepCard, calc_answer, facts, value,
};

/// What the panel edits.
#[derive(Clone, Copy)]
pub(crate) struct Edited<'a> {
    /// The side being edited, as it would be saved.
    pub side: Option<&'a BoFile>,
    /// The whole file.
    pub file: Option<&'a BoFile>,
    /// The selected step.
    pub step: Option<usize>,
}

/// Draws the panel.
pub(crate) fn paint(p: &Painter, g: &Gfx, r: &Rects, edited: Edited<'_>, ed: &Editor, hover: Option<Hit>) {
    let Edited { side, file: f, step } = edited;
    let fonts = &g.fonts;
    let t = s::tr();
    let pr = r.panel;
    p.fill(pr, rgba(PANEL, 1.0));
    p.fill(rect(pr.left, pr.top, pr.left + 1.0, pr.bottom), rgba(BORDER, 1.0));
    p.clip(pr);
    let (x0, x1) = (pr.left + PAD, pr.right - PAD);

    for (text, y) in &r.headings {
        p.text(text, &fonts.section, rect(x0, *y, x1, *y + 20.0), rgba(MUTED, 1.0));
    }
    if let Some(StepCard { item, name, kind, rect: c }) = &r.step_card {
        paint_card(p, g, *item, name, kind, *c, &r.ctx);
    }
    for Credit { label, names, top: y } in &r.credits {
        p.text(label, &fonts.small, rect(x0, *y + 2.0, x0 + LABEL_W, *y + 20.0), rgba(MUTED, 1.0));
        for (k, name) in names.iter().enumerate() {
            let ny = *y + k as f32 * 20.0;
            p.text(name, &fonts.body, rect(x0 + LABEL_W + 8.0, ny, x1, ny + 20.0), rgba(TEXT, 1.0));
        }
    }
    for InfoRow { label: lab, value: val, top: y } in &r.rows {
        p.text(lab, &fonts.small, rect(x0, *y + 4.0, x0 + LABEL_W, *y + ROW_H - 4.0), rgba(MUTED, 1.0));
        p.text(val, &fonts.body, rect(x0 + LABEL_W + 8.0, *y + 2.0, x1, *y + ROW_H - 4.0), rgba(TEXT, 1.0));
    }
    for (text, b) in &r.buttons {
        p.text(text, &fonts.small, rect(b.left, b.top + 5.0, b.right, b.bottom), rgba(MUTED, 1.0));
    }
    for (text, b) in &r.hints {
        crate::ui::shell::paint_wrapped(p, g, text, *b);
    }
    if let Some(Note { text, color, rect: b }) = &r.rules {
        let (color, b) = (*color, *b);
        p.fill_round(b, 4.0, rgba(color, 0.10));
        p.fill_round(rect(b.left, b.top, b.left + 3.0, b.bottom), 1.5, rgba(color, 0.9));
        crate::ui::shell::paint_wrapped_in(p, g, text, rect(b.left + 10.0, b.top + 5.0, b.right - 6.0, b.bottom), &fonts.small, TEXT);
    }
    if let Some(Note { text, color, rect: b }) = &r.banner {
        let (color, b) = (*color, *b);
        p.fill_round(b, 4.0, rgba(color, 0.10));
        p.fill_round(rect(b.left, b.top, b.left + 3.0, b.bottom), 1.5, rgba(color, 0.9));
        crate::ui::shell::paint_wrapped_in(p, g, text, rect(b.left + 10.0, b.top + 6.0, b.right - 6.0, b.bottom), &fonts.small, TEXT);
    }
    if let Some((minimap, b)) = &r.minimap {
        minimap.paint(p, *b);
    }
    for (line, b) in &r.map {
        let (font, color) = match line.kind {
            MapLineKind::Title | MapLineKind::Subheading => (&fonts.bold, TEXT),
            MapLineKind::Caveat => (&fonts.small, WARNING),
            MapLineKind::Heading | MapLineKind::Text => (&fonts.small, TEXT),
        };
        crate::ui::shell::paint_wrapped_in(p, g, &line.text, *b, font, color);
    }
    for Note { text, color, rect: b } in &r.warnings {
        let (color, b) = (*color, *b);
        p.fill_round(b, 4.0, rgba(color, 0.10));
        p.fill_round(rect(b.left, b.top, b.left + 3.0, b.bottom), 1.5, rgba(color, 0.9));
        crate::ui::shell::paint_wrapped_in(p, g, text, rect(b.left + 10.0, b.top + 6.0, b.right - 6.0, b.bottom), &fonts.small, TEXT);
    }

    for &(h, b) in &r.hits {
        let on = hover == Some(h);
        match h {
            Hit::Field(field) => {
                if let (Some(f), Some(sf)) = (f, side) {
                    paint_field(p, g, b, field, FieldDoc { file: f, side: sf, step }, ed, on);
                }
            }
            Hit::Side(i) => {
                let Some(SidePlayer { label: PlayerLabel { name, race, color }, reference }) = r.ctx.players.get(i) else { continue };
                let editing = i == r.ctx.side;
                let swatch_on = hover == Some(Hit::PlayerColor(i));
                p.fill_round(b, 6.0, rgba(if on || swatch_on { CARD_HOVER } else { CARD }, 1.0));
                let inset = rect(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5);
                p.stroke_round(inset, 6.0, rgba(if editing { *color } else { BORDER }, if editing { 0.9 } else { 1.0 }), 1.0);
                if editing {
                    p.fill_round(rect(b.left, b.top, b.left + 4.0, b.bottom), 2.0, rgba(*color, 1.0));
                }
                // The colour swatch: a button (ring and a small pencil) that
                // opens the colour choice.
                let mid = f32::midpoint(b.top, b.bottom);
                let cx = b.left + 18.0;
                p.circle(cx, mid, 9.0, rgba(*color, 1.0));
                p.ring(cx, mid, 11.5, rgba(if swatch_on { TEXT } else { MUTED }, if swatch_on { 1.0 } else { 0.6 }), 1.0);
                let pen = rect(cx + 3.0, mid + 2.0, cx + 15.0, mid + 14.0);
                p.circle(cx + 8.5, mid + 8.0, 6.0, rgba(BG, 1.0));
                p.text("\u{E70F}", &fonts.icons, pen, rgba(if swatch_on { TEXT } else { MUTED }, 1.0));
                // Name, then a padlock for a reference line.
                let name_r = rect(b.left + 40.0, b.top, b.right - 64.0, b.bottom);
                p.text(name, &fonts.bold, name_r, rgba(TEXT, if editing { 1.0 } else { 0.75 }));
                if *reference {
                    p.text("\u{E72E}", &fonts.icons, rect(b.right - 60.0, mid - 8.0, b.right - 44.0, mid + 8.0), rgba(MUTED, 1.0));
                }
                // The race as its worker's icon, in the player's colour; its name on hover.
                let at = (b.right - 22.0, mid);
                crate::ui::shell::race_icon(p, g, *race, *color, at, 26.0, 1.0);
                if swatch_on {
                    let tip = s::tr().change_color;
                    let w = g.measure(tip, &fonts.small) + 14.0;
                    let tr = rect(cx - 10.0, b.bottom + 4.0, cx - 10.0 + w, b.bottom + 24.0);
                    p.fill_round(tr, 4.0, rgba(PANEL, 0.98));
                    p.stroke_round(tr, 4.0, rgba(BORDER, 1.0), 1.0);
                    crate::ui::view::centered(p, g, tip, &fonts.small, tr, rgba(TEXT, 1.0));
                }
            }
            Hit::AddOpponent => {
                p.fill_round(b, 6.0, rgba(if on { CARD_HOVER } else { PANEL }, 1.0));
                p.stroke_round(
                    rect(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5),
                    6.0,
                    rgba(if on { ACCENT } else { BORDER }, 1.0),
                    1.0,
                );
                crate::ui::view::centered(p, g, t.editor_add_opponent, &fonts.body, b, rgba(if on { TEXT } else { MUTED }, 1.0));
            }
            Hit::Group(gr) => {
                let active = ed.group == gr;
                let bg = if active {
                    CARD_HOVER
                } else if on {
                    CARD
                } else {
                    PANEL
                };
                p.fill_round(b, 4.0, rgba(bg, 1.0));
                if active {
                    p.fill(rect(b.left + 8.0, b.bottom - 2.0, b.right - 8.0, b.bottom), rgba(ACCENT, 1.0));
                }
                crate::ui::view::centered(p, g, gr.label(), &fonts.small, b, rgba(if active { TEXT } else { MUTED }, 1.0));
            }
            Hit::Item(item) => {
                let a = r.ctx.avail.iter().find(|(i, _)| *i == item).map_or(Availability::Ready, |(_, a)| *a);
                let inset = rect(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5);
                let icon_r = rect(b.left + 2.0, b.top + 2.0, b.right - 2.0, b.bottom - 2.0);
                match a {
                    // Available: in the player's colour.
                    Availability::Ready => {
                        p.fill_round(b, 4.0, rgba(if on { CARD_HOVER } else { CARD }, 1.0));
                        p.stroke_round(inset, 4.0, rgba(r.ctx.tint, if on { 1.0 } else { 0.45 }), 1.0);
                        if item == Item::Scout
                            && let Some(worker) = r.ctx.worker
                        {
                            p.scout_icon(worker, icon_r, rgba(r.ctx.tint, 1.0), 1.0);
                        } else {
                            crate::ui::view::item_image(p, item, icon_r, r.ctx.tint, 1.0);
                        }
                    }
                    // Waiting for a build to finish: grey, with an hourglass.
                    Availability::Wait { .. } => {
                        p.fill_round(b, 4.0, rgba(if on { CARD_HOVER } else { PANEL }, 1.0));
                        p.stroke_round(inset, 4.0, rgba(WARNING, if on { 0.9 } else { 0.45 }), 1.0);
                        crate::ui::view::item_image(p, item, icon_r, r.ctx.tint, 0.45);
                        badge(p, g, b, "\u{E916}", WARNING);
                    }
                    // A requirement is missing: faint grey, with a padlock.
                    Availability::Locked(_) => {
                        p.fill_round(b, 4.0, rgba(PANEL, 1.0));
                        p.stroke_round(inset, 4.0, rgba(if on { MUTED } else { BORDER }, 1.0), 1.0);
                        crate::ui::view::item_image(p, item, icon_r, r.ctx.tint, 0.22);
                        badge(p, g, b, "\u{E72E}", MUTED);
                    }
                }
            }
            Hit::Delete | Hit::Duplicate => {
                let text = if h == Hit::Delete { t.editor_delete } else { t.editor_duplicate };
                p.fill_round(b, 5.0, rgba(if on { CARD_HOVER } else { CARD }, 1.0));
                p.stroke_round(rect(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5), 5.0, rgba(BORDER, 1.0), 1.0);
                let color = if h == Hit::Delete && on { DANGER } else { TEXT };
                crate::ui::view::centered(p, g, text, &fonts.body, b, rgba(color, 1.0));
            }
            Hit::Minimap => {
                if on {
                    p.stroke_round(b, 0.0, rgba(ACCENT, 1.0), 2.0);
                }
            }
            Hit::OpenMap => {
                p.fill_round(b, 5.0, rgba(if on { CARD_HOVER } else { CARD }, 1.0));
                p.stroke_round(rect(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5), 5.0, rgba(BORDER, 1.0), 1.0);
                crate::ui::view::centered(p, g, t.big_map_open, &fonts.body, b, rgba(ACCENT, 1.0));
            }
            Hit::Suggest(i) => {
                let Some((id, title)) = ed.suggestions.get(i) else { continue };
                let picked = i == ed.pick;
                p.fill(b, rgba(if on || picked { CARD_HOVER } else { CARD }, 1.0));
                if picked {
                    p.fill(rect(b.left, b.top, b.left + 2.0, b.bottom), rgba(ACCENT, 1.0));
                }
                let w = b.right - b.left;
                if ed.focus.and_then(field_choices).is_some() {
                    p.text(&choice_label(id), &fonts.small, rect(b.left + 8.0, b.top, b.right - 6.0, b.bottom), rgba(TEXT, 1.0));
                    continue;
                }
                p.text(id, &fonts.small, rect(b.left + 8.0, b.top, b.left + w * 0.62, b.bottom), rgba(TEXT, 1.0));
                p.text(title, &fonts.small, rect(b.left + w * 0.62, b.top, b.right - 6.0, b.bottom), rgba(MUTED, 1.0));
            }
            Hit::Tab(tab) => {
                let active = ed.tab == tab;
                p.fill_round(
                    b,
                    4.0,
                    rgba(
                        if active {
                            CARD_HOVER
                        } else if on {
                            CARD
                        } else {
                            PANEL
                        },
                        1.0,
                    ),
                );
                if active {
                    p.fill(rect(b.left + 8.0, b.bottom - 2.0, b.right - 8.0, b.bottom), rgba(ACCENT, 1.0));
                }
                crate::ui::view::centered(p, g, tab.label(), &fonts.small, b, rgba(if active { TEXT } else { MUTED }, 1.0));
            }
            Hit::EditHelp => {
                p.fill_round(b, 5.0, rgba(if on { CARD_HOVER } else { CARD }, 1.0));
                p.stroke_round(rect(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5), 5.0, rgba(BORDER, 1.0), 1.0);
                crate::ui::view::centered(p, g, t.editor_edit_help, &fonts.body, b, rgba(TEXT, 1.0));
            }
            Hit::MapList | Hit::MapPick(_) | Hit::OwnBase(_) | Hit::EnemyBase(_) => {
                let Some(choice) = r.choices.iter().find(|c| c.hit == h) else { continue };
                p.fill_round(b, 4.0, rgba(if on || choice.chosen { CARD_HOVER } else { CARD }, 1.0));
                let inset = rect(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5);
                p.stroke_round(inset, 4.0, rgba(if choice.chosen { ACCENT } else { BORDER }, 1.0), 1.0);
                if matches!(h, Hit::OwnBase(_) | Hit::EnemyBase(_)) {
                    crate::ui::view::centered(p, g, &choice.text, &fonts.body, b, rgba(if choice.chosen { TEXT } else { MUTED }, 1.0));
                    continue;
                }
                let middle = f32::midpoint(b.top, b.bottom);
                p.text(&choice.text, &fonts.small, rect(b.left + 8.0, middle - 9.0, b.right - 24.0, b.bottom), rgba(TEXT, 1.0));
                if choice.list {
                    let arrow = if ed.map.open { "\u{E70E}" } else { "\u{E70D}" };
                    crate::ui::view::centered(
                        p,
                        g,
                        arrow,
                        &fonts.icons,
                        rect(b.right - 22.0, b.top, b.right - 4.0, b.bottom),
                        rgba(MUTED, 1.0),
                    );
                }
            }
            Hit::Panel | Hit::Scrollbar | Hit::PlayerColor(_) => {}
        }
    }
    if let Some((text, y)) = &r.help_source {
        p.text(text, &fonts.small, rect(x0, *y, x1, *y + 18.0), rgba(MUTED, 1.0));
    }
    for HelpRow { text, line: kind, rect: b } in &r.help {
        match kind {
            HelpLine::Heading => p.text(text, &fonts.bold, rect(b.left, b.top + 4.0, b.right, b.bottom), rgba(TEXT, 1.0)),
            HelpLine::Text => p.text(text, &fonts.small, *b, rgba(TEXT, 0.9)),
            HelpLine::Gap => {}
        }
    }
    if let Some(b) = r.calc {
        let typed = if ed.focus == Some(Field::Calc) { &ed.text } else { &ed.calc };
        let (text, color) = match calc_answer(typed) {
            Some(a) => (a, TEXT),
            None => (t.calc_bad.to_owned(), WARNING),
        };
        crate::ui::shell::paint_wrapped_in(p, g, &text, b, &fonts.small, color);
    }
    if let Some(b) = r.status {
        paint_status(p, g, r, b, hover);
    }
    if let Some(th) = r.thumb {
        let strong = hover == Some(Hit::Scrollbar);
        p.fill_round(th, 3.0, rgba(if strong { MUTED } else { BORDER }, 1.0));
    }
    p.unclip();
}

/// The selected step's card: the big icon in the player's colour on the
/// left, the name, its kind and the step's fields on the right.
pub(super) fn paint_card(p: &Painter, g: &Gfx, item: Item, name: &str, kind: &str, c: D2D_RECT_F, ctx: &PaletteContext) {
    let tint = ctx.tint;
    let fonts = &g.fonts;
    p.fill_round(c, 8.0, rgba(CARD, 1.0));
    p.stroke_round(rect(c.left + 0.5, c.top + 0.5, c.right - 0.5, c.bottom - 0.5), 8.0, rgba(tint, 0.55), 1.0);
    p.fill_round(rect(c.left, c.top + 10.0, c.left + 3.0, c.bottom - 10.0), 1.5, rgba(tint, 1.0));
    let mid = f32::midpoint(c.top, c.bottom);
    let box_ = rect(c.left + 10.0, mid - CARD_ICON / 2.0, c.left + 10.0 + CARD_ICON, mid + CARD_ICON / 2.0);
    p.fill_round(box_, 8.0, rgba(BG, 0.85));
    p.fill_round(box_, 8.0, rgba(tint, 0.10));
    p.stroke_round(rect(box_.left + 0.5, box_.top + 0.5, box_.right - 0.5, box_.bottom - 0.5), 8.0, rgba(tint, 0.8), 1.0);
    let icon = rect(box_.left + 6.0, box_.top + 6.0, box_.right - 6.0, box_.bottom - 6.0);
    if item == Item::Scout
        && let Some(worker) = ctx.worker
    {
        p.scout_icon(worker, icon, rgba(tint, 1.0), 1.0);
    } else {
        crate::ui::view::item_image(p, item, icon, tint, 1.0);
    }
    let rx = box_.right + 12.0;
    p.text(name, &fonts.bold, rect(rx, c.top + 8.0, c.right - 10.0, c.top + 28.0), rgba(TEXT, 1.0));
    p.text(kind, &fonts.small, rect(rx, c.top + 24.0, c.right - 10.0, c.top + 40.0), rgba(tint, 1.0));
}

/// A small icon in the bottom-right corner of a palette cell.
pub(super) fn badge(p: &Painter, g: &Gfx, b: D2D_RECT_F, glyph: &str, color: u32) {
    let c = rect(b.right - 15.0, b.bottom - 15.0, b.right - 1.0, b.bottom - 1.0);
    p.fill_round(c, 7.0, rgba(BG, 0.9));
    crate::ui::view::centered(p, g, glyph, &g.fonts.icons, rect(c.left, c.top + 1.0, c.right, c.bottom), rgba(color, 1.0));
}

/// The box under the palette: what the item pointed at needs and how to
/// make it possible, in the manner of the game's own tooltips.
pub(super) fn paint_status(p: &Painter, g: &Gfx, r: &Rects, b: D2D_RECT_F, hover: Option<Hit>) {
    let fonts = &g.fonts;
    p.fill_round(b, 5.0, rgba(BG, 0.6));
    p.stroke_round(rect(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5), 5.0, rgba(BORDER, 1.0), 1.0);
    let inner = rect(b.left + 10.0, b.top + 8.0, b.right - 8.0, b.bottom - 6.0);
    let Some(Hit::Item(item)) = hover else {
        crate::ui::shell::paint_wrapped_in(p, g, s::tr().avail_hint, inner, &fonts.small, FAINT);
        return;
    };
    let Some(&(_, a)) = r.ctx.avail.iter().find(|(i, _)| *i == item) else { return };
    let (why, how) = s::availability(&s::item_label(item, 0), a, &bo::clock(r.ctx.at));
    let how = format!(
        "{how}
{}",
        time_line(item)
    );
    let color = match a {
        Availability::Ready => r.ctx.tint,
        Availability::Wait { .. } => WARNING,
        Availability::Locked(_) => DANGER,
    };
    p.fill_round(rect(b.left, b.top, b.left + 3.0, b.bottom), 1.5, rgba(color, 0.9));
    crate::ui::shell::paint_wrapped_in(p, g, &why, rect(inner.left, inner.top, inner.right, inner.top + 38.0), &fonts.small, TEXT);
    crate::ui::shell::paint_wrapped_in(p, g, &how, rect(inner.left, inner.top + 38.0, inner.right, inner.bottom), &fonts.small, MUTED);
    // What it is like, or what it improves.
    let mut y = b.top + STATUS_H;
    for fact in facts::of(item) {
        let label_w = (g.measure(&fact.label, &fonts.small) + 8.0).min((inner.right - inner.left) * 0.45);
        p.text(&fact.label, &fonts.small, rect(inner.left, y, inner.left + label_w, y + FACT_H), rgba(MUTED, 1.0));
        p.text(&fact.value, &fonts.small, rect(inner.left + label_w, y, inner.right, y + FACT_H), rgba(TEXT, 1.0));
        y += FACT_H;
    }
}

/// How long an item takes and the animation added at its end, if any.
pub(super) fn time_line(item: Item) -> String {
    let t = s::tr();
    let base = match item {
        Item::Unit(id) | Item::Building(id) => replay::data::unit(id).map_or(0, |d| u32::from(d.time)),
        _ => bo::build_time(item, 0),
    };
    let mut line = t.item_time.replace("{s}", &s::decimal(f64::from(base) * 0.042, 1)).replace("{f}", &base.to_string());
    if let Item::Unit(id) | Item::Building(id) = item {
        use replay::data::Finish;
        let fin = replay::data::finish(id);
        let text = match fin {
            Finish::WarpIn => Some(t.anim_warp),
            Finish::Construction => Some(t.anim_construct),
            Finish::Unit => Some(t.anim_unit),
            Finish::None => None,
        };
        if let Some(text) = text {
            line.push_str(" · ");
            line.push_str(&text.replace("{f}", &fin.frames().to_string()));
        }
    }
    line
}

/// The document a field shows.
#[derive(Clone, Copy)]
pub(super) struct FieldDoc<'a> {
    file: &'a BoFile,
    side: &'a BoFile,
    step: Option<usize>,
}

/// Draws a text field: its label, its box, and the text with the caret and
/// the selection when it is being edited.
pub(super) fn paint_field(p: &Painter, g: &Gfx, b: D2D_RECT_F, field: Field, doc: FieldDoc<'_>, ed: &Editor, hovered: bool) {
    let FieldDoc { file: f, side, step } = doc;
    let fonts = &g.fonts;
    let lw = if matches!(field, Field::Time | Field::Frame | Field::Supply | Field::Note | Field::Place) { CARD_LABEL_W } else { LABEL_W };
    p.text(label(field), &fonts.small, rect(b.left - lw, b.top + 4.0, b.left - 6.0, b.bottom), rgba(MUTED, 1.0));
    let editing = ed.focus == Some(field);
    let choice = field_choices(field).is_some();
    p.fill_round(b, 4.0, rgba(if editing { BG } else { CARD }, 1.0));
    let border = if editing && ed.invalid {
        DANGER
    } else if editing {
        ACCENT
    } else if hovered {
        MUTED
    } else {
        BORDER
    };
    p.stroke_round(rect(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5), 4.0, rgba(border, 1.0), 1.0);
    let inner = rect(b.left + 7.0, b.top, b.right - 7.0, b.bottom);
    if choice {
        // A list of fixed values: the value in capitals and the arrow.
        let v = value(f, side, step, field);
        p.text(
            &choice_label(&v),
            &fonts.body,
            rect(inner.left, b.top + 1.0, inner.right - 16.0, b.bottom),
            rgba(if v.is_empty() { FAINT } else { TEXT }, 1.0),
        );
        let arrow = if editing { "\u{E70E}" } else { "\u{E70D}" };
        crate::ui::view::centered(p, g, arrow, &fonts.icons, rect(b.right - 22.0, b.top, b.right - 4.0, b.bottom), rgba(MUTED, 1.0));
        return;
    }
    p.clip(inner);
    if editing {
        let caret_x = g.measure(&ed.text[..ed.caret], &fonts.body);
        // Keep the caret in sight when the text is longer than the box.
        let shift = (caret_x - (inner.right - inner.left - 2.0)).max(0.0);
        let x = inner.left - shift;
        if ed.anchor != ed.caret {
            let (a, c) = (ed.anchor.min(ed.caret), ed.anchor.max(ed.caret));
            let (xa, xc) = (g.measure(&ed.text[..a], &fonts.body), g.measure(&ed.text[..c], &fonts.body));
            p.fill(rect(x + xa, b.top + 5.0, x + xc, b.bottom - 5.0), rgba(ACCENT, 0.35));
        }
        p.text(&ed.text, &fonts.body, rect(x, b.top + 1.0, x + 4000.0, b.bottom), rgba(TEXT, 1.0));
        p.fill(rect(x + caret_x, b.top + 6.0, x + caret_x + 1.0, b.bottom - 6.0), rgba(TEXT, 1.0));
    } else {
        let v = if field == Field::Calc { ed.calc.clone() } else { value(f, side, step, field) };
        match placeholder(field) {
            Some(hint) if v.is_empty() => {
                p.text(hint, &fonts.small, rect(inner.left, b.top + 1.0, inner.right + 4000.0, b.bottom), rgba(FAINT, 1.0));
            }
            _ => p.text(&v, &fonts.body, rect(inner.left, b.top + 1.0, inner.right + 4000.0, b.bottom), rgba(TEXT, 1.0)),
        }
    }
    p.unclip();
}

/// Label of a field.
pub(super) fn label(field: Field) -> &'static str {
    let t = s::tr();
    match field {
        Field::Title => t.editor_title,
        Field::Matchup => t.editor_matchup,
        Field::Tags => t.editor_tags,
        Field::Notes => t.editor_notes,
        Field::Time => t.editor_time,
        Field::Frame => t.editor_frame,
        Field::Supply => t.editor_supply,
        Field::Note => t.editor_note,
        Field::Place => t.editor_place,
        Field::Calc => t.calc_label,
        Field::Key("id") => "id",
        Field::Key("type") => t.key_type,
        Field::Key("difficulty") => t.key_difficulty,
        Field::Key("era") => t.key_era,
        Field::Key("alias") => t.key_alias,
        Field::Key("counters") => t.key_counters,
        Field::Key("counters-soft") => t.key_counters_soft,
        Field::Key("main-vs") => t.key_main_vs,
        Field::Key("map-strong") => t.key_map_strong,
        Field::Key("map-weak") => t.key_map_weak,
        Field::Key("checkpoint") => t.key_checkpoint,
        Field::Key("scout") => t.key_scout,
        Field::Key("reference") => t.key_reference,
        Field::Key("contributor") => t.key_contributor,
        Field::Key(k) => k,
    }
}

/// What an empty field is for, shown faint inside it.
pub(super) fn placeholder(field: Field) -> Option<&'static str> {
    let t = s::tr();
    Some(match field {
        Field::Tags => t.hint_tags,
        Field::Notes => t.hint_notes,
        Field::Key("alias") => t.hint_alias,
        Field::Key("counters" | "counters-soft" | "main-vs") => t.hint_counters,
        Field::Key("map-strong" | "map-weak") => t.hint_maps,
        Field::Key("checkpoint") => t.hint_checkpoint,
        Field::Key("scout") => t.hint_scout,
        Field::Key("reference") => t.hint_reference,
        Field::Calc => t.calc_hint,
        _ => return None,
    })
}
