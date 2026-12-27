//! The header: title, players and the toolbar's drawing.

use replay::build_order::Item;
use replay::ids::{TechType, UnitType};
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_COLOR_F};

use crate::platform::gfx::{Fonts, Gfx, Painter, rect, rgba};
use crate::strings as s;
use crate::ui::layout::{self, Category, ViewMode};
use crate::ui::theme::{ACCENT, BG, BORDER, CARD, CARD_HOVER, FAINT, MUTED, PANEL, TEXT, card_color};

use super::toolbar::{active, glyph_room, label};
use super::{
    Action, BAND_Y, Filter, HEADER_H, Hover, PILL_H, PILL_W, PLAYERS_Y, TITLE_Y, TOOLBAR_H, TOOLBAR_Y, ViewState, centered, clock, pcolor,
};

/// Header: title, folder, player chips and toolbar.
pub(super) fn paint_header(p: &Painter, g: &Gfx, v: &ViewState, width: f32) {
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
            let x = f32::midpoint(w[0].right, w[1].left).round() + 0.5;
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
                p.circle(r.left + 15.0, f32::midpoint(r.top, r.bottom), 4.5, rgba(color, alpha));
                // Race and how many steps the view shows of the player.
                let n = v.counts.get(pi).copied().unwrap_or(0);
                // The race as its worker's icon; its name on hover.
                let race = doc.players[pi].player.race;
                let count = format!("({n})");
                let rw = g.measure(&count, &f.small);
                let icon_x = r.right - rw - 26.0;
                let mid = f32::midpoint(r.top, r.bottom);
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
            let gx = if b.compact { f32::midpoint(r.left, r.right) } else { r.left + 17.0 };
            let gy = f32::midpoint(r.top, r.bottom);
            let a = if on { 1.0 } else { 0.55 };
            if let Action::Toggle(flt) = b.action {
                glyph(p, filter_category(flt), filter_item(flt), gx, gy, a);
            } else {
                // A small duration bar.
                p.line(gx - 5.0, gy, gx + 6.0, gy, rgba(MUTED, a), 2.5);
                p.line(gx + 6.0, gy - 3.5, gx + 6.0, gy + 3.5, rgba(MUTED, a), 1.5);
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
pub(super) fn filter_category(f: Filter) -> Category {
    match f {
        Filter::Workers => Category::Worker,
        Filter::Units => Category::Unit,
        Filter::Buildings => Category::Building,
        _ => Category::Research,
    }
}

/// Item a filter button stands for, for its legend shape.
pub(super) fn filter_item(f: Filter) -> Item {
    match f {
        Filter::Research => Item::Tech(TechType::STIM_PACKS),
        _ => Item::Unit(UnitType::MARINE),
    }
}

/// Small shape that tells the kind of item: ring = worker, dot = unit,
/// square = building, outlined square = technology, chevron = upgrade.
pub(super) fn glyph(p: &Painter, cat: Category, item: Item, x: f32, y: f32, alpha: f32) {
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

/// Draws a time mark centred at a window point.
pub(super) fn pill(p: &Painter, f: &Fonts, (x, y): (f32, f32), text: &str, stroke: D2D1_COLOR_F, fill: D2D1_COLOR_F, ink: D2D1_COLOR_F) {
    let w = if text.len() > 5 { PILL_W + 8.0 } else { PILL_W };
    let r = rect(x - w / 2.0, y - PILL_H / 2.0, x + w / 2.0, y + PILL_H / 2.0);
    p.fill_round(r, PILL_H / 2.0, rgba(BG, 1.0));
    p.fill_round(r, PILL_H / 2.0, fill);
    p.stroke_round(r, PILL_H / 2.0, stroke, 1.0);
    p.text(text, &f.mono_center, r, ink);
}
