//! Drawing the dialogs.

use replay::build_order::Item;
use replay::header::Race;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

use crate::platform::gfx::{Gfx, Painter, rect, rgba};
use crate::strings as s;
use crate::ui::theme::{ACCENT, BG, BORDER, CARD, CARD_HOVER, MUTED, PANEL, SHADOW, TEXT, player_color};
use crate::ui::view::PlayerLabel;

use super::{By, Dest, Dialog, EMAIL, Form, GITHUB_MARK, Hit, Input, Label, Style, W, What, parse_time};

impl Dialog {
    /// Draws the dialog over a dimmed window.
    pub(crate) fn paint(&self, p: &Painter, g: &Gfx, width: f32, height: f32, hover: Option<Hit>) {
        let f = &g.fonts;
        let t = s::tr();
        p.fill(rect(0.0, 0.0, width, height), rgba(SHADOW, 0.55));
        let pr = self.rects.panel;
        p.fill_round(rect(pr.left - 3.0, pr.top - 1.0, pr.right + 3.0, pr.bottom + 8.0), 12.0, rgba(SHADOW, 0.3));
        p.fill_round(pr, 10.0, rgba(PANEL, 1.0));
        p.stroke_round(rect(pr.left + 0.5, pr.top + 0.5, pr.right - 0.5, pr.bottom - 0.5), 10.0, rgba(BORDER, 1.0), 1.0);
        for Label { text, rect: b, style: st } in &self.rects.labels {
            match st {
                Style::Title => {
                    // The dialog's icon in a tile, then its title.
                    let tile = rect(b.left, b.top - 2.0, b.left + 32.0, b.top + 30.0);
                    p.fill_round(tile, 8.0, rgba(ACCENT, 0.16));
                    p.stroke_round(rect(tile.left + 0.5, tile.top + 0.5, tile.right - 0.5, tile.bottom - 0.5), 8.0, rgba(ACCENT, 0.5), 1.0);
                    crate::ui::view::centered(p, g, self.icon(), &f.icons, tile, rgba(ACCENT, 1.0));
                    p.text(text, &f.title, rect(b.left + 44.0, b.top, b.right, b.bottom), rgba(TEXT, 1.0));
                }
                Style::Section => p.text(text, &f.section, *b, rgba(MUTED, 1.0)),
                Style::Label => p.text(text, &f.small, *b, rgba(MUTED, 1.0)),
                Style::Note => crate::ui::shell::paint_wrapped_in(p, g, text, *b, &f.small, MUTED),
                Style::Body => crate::ui::shell::paint_wrapped_in(p, g, text, *b, &f.body, TEXT),
                Style::Key => {
                    p.fill_round(*b, 5.0, rgba(CARD, 1.0));
                    p.fill_round(rect(b.left, b.bottom - 3.0, b.right, b.bottom), 2.0, rgba(BORDER, 1.0));
                    p.stroke_round(rect(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5), 5.0, rgba(BORDER, 1.0), 1.0);
                    crate::ui::view::centered(p, g, text, &f.small, rect(b.left, b.top, b.right, b.bottom - 2.0), rgba(TEXT, 1.0));
                }
                Style::Hero => crate::ui::view::centered(p, g, text, &f.title, *b, rgba(TEXT, 1.0)),
                Style::Center => {
                    let w = g.measure(text, &f.small);
                    let x = (f32::midpoint(b.left, b.right) - w / 2.0).max(b.left);
                    crate::ui::shell::paint_wrapped_in(p, g, text, rect(x, b.top, b.right, b.bottom), &f.small, MUTED);
                }
            }
        }
        if let Some(b) = self.rects.icon {
            p.app_icon(b);
        }
        // A race's name, drawn last over everything.
        let mut tip: Option<(Race, (f32, f32))> = None;
        // Text boxes last, over the rows they sit on.
        let mut hits = self.rects.hits.clone();
        hits.sort_by_key(|(h, _)| matches!(h, Hit::Input(_)));
        for &(h, b) in &hits {
            let on = hover == Some(h);
            match (&self.form, h) {
                (Form::Save(form), Hit::What(w)) => {
                    if let Some(tp) =
                        player_chip(p, g, b, w, &form.players, ChipLook { selected: form.what == w, hovered: on }, t.save_both)
                    {
                        tip = Some(tp);
                    }
                }
                (Form::Save(form), Hit::Dest(d)) => {
                    let enabled = d != Dest::Study || form.study.is_some();
                    let selected = form.dest == d;
                    chip(p, b, selected, on && enabled, 8.0);
                    let a = if enabled { 1.0 } else { 0.45 };
                    let cy = b.top + 17.0;
                    p.ring(b.left + 16.0, cy, 6.5, rgba(if selected { ACCENT } else { MUTED }, a), 1.5);
                    if selected {
                        p.circle(b.left + 16.0, cy, 3.5, rgba(ACCENT, 1.0));
                    }
                    let (title, sub) = match d {
                        Dest::Pc => (t.save_pc.to_owned(), t.save_pc_sub.to_owned()),
                        Dest::Study => match &form.study {
                            Some(name) => (s::save_study(name), t.save_study_sub.to_owned()),
                            None => (t.save_study_none.to_owned(), t.save_study_closed.to_owned()),
                        },
                        Dest::Mine => (t.save_mine.to_owned(), s::save_mine_sub(&form.matchup)),
                    };
                    p.text(&title, &f.bold, rect(b.left + 32.0, b.top + 6.0, b.right - 10.0, b.top + 26.0), rgba(TEXT, a));
                    p.text(&sub, &f.small, rect(b.left + 32.0, b.top + 25.0, b.right - 10.0, b.bottom - 4.0), rgba(MUTED, a));
                }
                (Form::Save(form), Hit::Folder(k)) => {
                    let selected = form.dest == Dest::Study && form.folder == k;
                    chip(p, b, selected, on, 14.0);
                    let name = &form.folders[k];
                    let text = if name.is_empty() { t.save_study_root } else { name.as_str() };
                    crate::ui::view::centered(p, g, text, &f.small, b, rgba(if selected { TEXT } else { MUTED }, 1.0));
                }
                (Form::Players(form), Hit::Two(two)) => {
                    chip(p, b, form.two == two, on, 8.0);
                    let text = if two { t.form_two } else { t.form_one };
                    crate::ui::view::centered(p, g, text, &f.body, b, rgba(TEXT, 1.0));
                }
                (Form::Players(form), Hit::Race(k, race)) => {
                    chip(p, b, form.p[k].race == race, on, 6.0);
                    // The worker's icon beside the race's name.
                    let name = crate::ui::shell::race_name(race);
                    let w = g.measure(name, &f.body) + 26.0;
                    let x = (b.left + b.right - w) / 2.0;
                    crate::ui::shell::race_icon(
                        p,
                        g,
                        race,
                        player_color(Some(form.p[k].color)),
                        (x + 10.0, f32::midpoint(b.top, b.bottom)),
                        22.0,
                        1.0,
                    );
                    p.text(name, &f.body, rect(x + 24.0, b.top, b.right, b.bottom), rgba(TEXT, 1.0));
                }
                (Form::About, Hit::Link(k)) => {
                    chip(p, b, false, on, 8.0);
                    let tile = rect(b.left + 8.0, b.top + 8.0, b.left + 40.0, b.bottom - 8.0);
                    p.fill_round(tile, 7.0, rgba(BG, 1.0));
                    let ir = rect(tile.left + 6.0, tile.top + 6.0, tile.right - 6.0, tile.bottom - 6.0);
                    if k == 0 {
                        p.mask(GITHUB_MARK, 48, ir, TEXT);
                    } else {
                        crate::ui::view::centered(p, g, "\u{E715}", &f.icons, tile, rgba(TEXT, 1.0));
                    }
                    let (head, value) =
                        if k == 0 { (t.about_repo, "github.com/cketiel/buildorderstudio") } else { (t.about_contact, EMAIL) };
                    p.text(head, &f.small, rect(b.left + 52.0, b.top + 6.0, b.right - 30.0, b.top + 22.0), rgba(MUTED, 1.0));
                    p.text(
                        value,
                        &f.bold,
                        rect(b.left + 52.0, b.top + 22.0, b.right - 30.0, b.bottom - 4.0),
                        rgba(if on { ACCENT } else { TEXT }, 1.0),
                    );
                    crate::ui::view::centered(
                        p,
                        g,
                        "\u{E8A7}",
                        &f.icons,
                        rect(b.right - 32.0, b.top, b.right - 8.0, b.bottom),
                        rgba(if on { ACCENT } else { MUTED }, 1.0),
                    );
                }
                (Form::Color(form), Hit::Swatch(c)) => {
                    let col = player_color(Some(c));
                    let chosen = form.color == c;
                    p.fill_round(b, 8.0, rgba(if on { CARD_HOVER } else { CARD }, 1.0));
                    let inset = rect(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5);
                    p.stroke_round(
                        inset,
                        8.0,
                        rgba(
                            if chosen {
                                TEXT
                            } else if on {
                                MUTED
                            } else {
                                BORDER
                            },
                            1.0,
                        ),
                        if chosen { 2.0 } else { 1.0 },
                    );
                    // The player's worker in that colour, as the game would draw it.
                    let pad = 6.0;
                    let ir = rect(b.left + pad, b.top + pad, b.right - pad, b.bottom - pad);
                    let worker = Item::Unit(replay::data::worker(form.race));
                    if !p.sprite(worker, ir, col, 1.0) {
                        p.circle(f32::midpoint(b.left, b.right), f32::midpoint(b.top, b.bottom), (b.right - b.left) / 3.0, rgba(col, 1.0));
                    }
                    p.fill_round(rect(b.left + 6.0, b.bottom - 7.0, b.right - 6.0, b.bottom - 3.0), 2.0, rgba(col, 1.0));
                }
                (Form::Players(form), Hit::Color(k, c)) => {
                    let (cx, cy) = (f32::midpoint(b.left, b.right), f32::midpoint(b.top, b.bottom));
                    if form.p[k].color == c {
                        p.ring(cx, cy, 13.0, rgba(TEXT, 1.0), 2.0);
                    } else if on {
                        p.ring(cx, cy, 13.0, rgba(MUTED, 1.0), 1.0);
                    }
                    p.circle(cx, cy, 9.5, rgba(player_color(Some(c)), 1.0));
                }
                (Form::Range(form), Hit::What(w)) => {
                    if let Some(tp) =
                        player_chip(p, g, b, w, &form.players, ChipLook { selected: form.what == w, hovered: on }, t.print_all)
                    {
                        tip = Some(tp);
                    }
                }
                (Form::Range(form), Hit::AllVariations(all)) => {
                    let selected = form.variations == Some(all);
                    chip(p, b, selected, on, 8.0);
                    let text = if all { t.print_all_lines } else { t.print_main_line };
                    crate::ui::view::centered(p, g, text, &f.body, b, rgba(if selected { TEXT } else { MUTED }, 1.0));
                }
                (Form::Range(form), Hit::By(by)) => {
                    let selected = form.by == by;
                    chip(p, b, selected, on, 8.0);
                    let cy = f32::midpoint(b.top, b.bottom);
                    p.ring(b.left + 16.0, cy, 6.5, rgba(if selected { ACCENT } else { MUTED }, 1.0), 1.5);
                    if selected {
                        p.circle(b.left + 16.0, cy, 3.5, rgba(ACCENT, 1.0));
                    }
                    let (title, sub) = match by {
                        By::End => (t.time_limit_none.to_owned(), String::new()),
                        By::Time => {
                            // While the time is typed, what it works out to so far.
                            let typed = (self.typing == Some(Input::Time)).then(|| parse_time(&self.input.text)).flatten();
                            let counts = form.steps_at(typed.unwrap_or(form.time));
                            let sub = counts.iter().map(|&(_, n)| s::bo_steps(n)).collect::<Vec<_>>().join(" · ");
                            (t.range_time.to_owned(), sub)
                        }
                        By::Steps => {
                            let typed = (self.typing == Some(Input::Steps)).then(|| self.input.text.trim().parse::<u32>().ok()).flatten();
                            let sub = form
                                .time_of(typed.unwrap_or(form.steps))
                                .map_or(String::new(), |fr| s::time_limit(fr * replay::build_order::MS_PER_FRAME / 1000));
                            (t.range_steps.to_owned(), sub)
                        }
                    };
                    let tw = g.measure(&title, &f.bold);
                    p.text(&title, &f.bold, rect(b.left + 32.0, b.top, b.left + 32.0 + tw + 4.0, b.bottom), rgba(TEXT, 1.0));
                    // What the other choice works out to, beside it.
                    if !sub.is_empty() {
                        let x = b.left + 40.0 + tw;
                        p.text(&format!("→ {sub}"), &f.small, rect(x, b.top, b.right - 110.0, b.bottom), rgba(MUTED, 1.0));
                    }
                }
                (_, Hit::Input(i)) => self.paint_input(p, g, b, i, on),
                (_, Hit::Ok) => {
                    let (icon, text) = match &self.form {
                        Form::Save(form) if form.dest == Dest::Pc => ("\u{E8B7}", t.btn_choose_folder),
                        Form::Save(_) => ("\u{E74E}", t.btn_save),
                        Form::Players(form) if form.adding => ("\u{E8FA}", t.btn_add),
                        Form::Players(_) => ("\u{E710}", t.btn_create),
                        Form::Range(form) if form.print => ("\u{E749}", t.btn_print),
                        Form::Range(_) | Form::Color(_) => ("\u{E73E}", t.btn_apply),
                        Form::About | Form::Shortcuts => ("\u{E8FB}", t.btn_close),
                        Form::Confirm(_) => ("\u{E74E}", t.btn_yes),
                    };
                    button(p, g, b, icon, text, true, on);
                }
                (_, Hit::No) => button(p, g, b, "\u{E74D}", t.btn_no, false, on),
                (_, Hit::Cancel) => button(p, g, b, "\u{E711}", t.btn_cancel, false, on),
                _ => {}
            }
        }
        let _ = tip; // Race names come from `shell::paint_race_tip`.
    }

    /// The icon of the dialog's title (Segoe MDL2 Assets).
    pub(super) fn icon(&self) -> &'static str {
        match &self.form {
            Form::Save(_) => "\u{E74E}",
            Form::Players(f) if f.adding => "\u{E8FA}",
            Form::Players(_) => "\u{E8A5}",
            Form::Range(f) if f.print => "\u{E749}",
            Form::Range(_) => "\u{E916}",
            Form::Color(_) => "\u{E790}",
            Form::About => "\u{E946}",
            Form::Confirm(_) => "\u{E7BA}",
            Form::Shortcuts => "\u{E765}",
        }
    }

    /// Width of the dialog.
    pub(super) fn width(&self) -> f32 {
        match self.form {
            Form::Shortcuts => 900.0,
            Form::About | Form::Confirm(_) => 460.0,
            _ => W,
        }
    }

    pub(super) fn paint_input(&self, p: &Painter, g: &Gfx, b: D2D_RECT_F, i: Input, hovered: bool) {
        let f = &g.fonts;
        let editing = self.typing == Some(i);
        p.fill_round(b, 5.0, rgba(if editing { BG } else { CARD }, 1.0));
        let border = if editing {
            ACCENT
        } else if hovered {
            MUTED
        } else {
            BORDER
        };
        p.stroke_round(rect(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5), 5.0, rgba(border, 1.0), 1.0);
        let inner = rect(b.left + 9.0, b.top, b.right - 9.0, b.bottom);
        p.clip(inner);
        if editing {
            let ed = &self.input;
            let caret_x = g.measure(&ed.text[..ed.caret], &f.body);
            let shift = (caret_x - (inner.right - inner.left - 2.0)).max(0.0);
            let x = inner.left - shift;
            if ed.anchor != ed.caret {
                let (a, c) = (ed.anchor.min(ed.caret), ed.anchor.max(ed.caret));
                let (xa, xc) = (g.measure(&ed.text[..a], &f.body), g.measure(&ed.text[..c], &f.body));
                p.fill(rect(x + xa, b.top + 6.0, x + xc, b.bottom - 6.0), rgba(ACCENT, 0.35));
            }
            p.text(&ed.text, &f.body, rect(x, b.top + 1.0, x + 4000.0, b.bottom), rgba(TEXT, 1.0));
            p.fill(rect(x + caret_x, b.top + 7.0, x + caret_x + 1.0, b.bottom - 7.0), rgba(TEXT, 1.0));
        } else {
            let text = self.text_of(i);
            let generic = matches!((&self.form, i), (Form::Players(fm), Input::Player(k)) if fm.p[k].auto);
            p.text(
                &text,
                &f.body,
                rect(inner.left, b.top + 1.0, inner.right + 4000.0, b.bottom),
                rgba(if generic { MUTED } else { TEXT }, 1.0),
            );
        }
        p.unclip();
    }
}

/// How a chip looks.
#[derive(Clone, Copy)]
pub(super) struct ChipLook {
    selected: bool,
    hovered: bool,
}

/// A chip to choose a player (colour, name, race icon in that colour) or
/// all of them. Returns where the race's name goes when pointed at.
pub(super) fn player_chip(
    p: &Painter,
    g: &Gfx,
    b: D2D_RECT_F,
    w: What,
    players: &[PlayerLabel],
    look: ChipLook,
    both: &str,
) -> Option<(Race, (f32, f32))> {
    let ChipLook { selected, hovered: on } = look;
    let f = &g.fonts;
    chip(p, b, selected, on, 8.0);
    let mid = f32::midpoint(b.top, b.bottom);
    match w {
        What::Player(i) => {
            let PlayerLabel { name, race, color } = players.get(i)?;
            p.circle(b.left + 16.0, mid, 4.5, rgba(*color, 1.0));
            p.text(name, &f.bold, rect(b.left + 28.0, b.top, b.right - 40.0, b.bottom), rgba(TEXT, 1.0));
            let at = (b.right - 20.0, mid);
            crate::ui::shell::race_icon(p, g, *race, *color, at, 24.0, 1.0);
            on.then_some((*race, (at.0, b.bottom + 4.0)))
        }
        What::Both => {
            p.text(both, &f.bold, rect(b.left + 16.0, b.top, b.right - 70.0, b.bottom), rgba(TEXT, 1.0));
            for (k, PlayerLabel { race, color, .. }) in players.iter().rev().enumerate() {
                crate::ui::shell::race_icon(p, g, *race, *color, (b.right - 20.0 - k as f32 * 26.0, mid), 24.0, 1.0);
            }
            None
        }
    }
}

/// A dialog button: an icon and its text, centred; `primary` is the filled one.
pub(super) fn button(p: &Painter, g: &Gfx, b: D2D_RECT_F, icon: &str, text: &str, primary: bool, on: bool) {
    let f = &g.fonts;
    let (font, ink) = if primary {
        p.fill_round(b, 6.0, rgba(ACCENT, if on { 1.0 } else { 0.85 }));
        (&f.bold, BG)
    } else {
        chip(p, b, false, on, 6.0);
        (&f.body, TEXT)
    };
    let w = 16.0 + 8.0 + g.measure(text, font);
    let x = (f32::midpoint(b.left, b.right) - w / 2.0).round();
    crate::ui::view::centered(p, g, icon, &f.icons, rect(x, b.top, x + 16.0, b.bottom), rgba(ink, 1.0));
    p.text(text, font, rect(x + 24.0, b.top, b.right, b.bottom), rgba(ink, 1.0));
}

pub(super) fn chip(p: &Painter, b: D2D_RECT_F, selected: bool, hovered: bool, radius: f32) {
    let inset = rect(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5);
    if selected {
        p.fill_round(b, radius, rgba(ACCENT, if hovered { 0.26 } else { 0.16 }));
        p.stroke_round(inset, radius, rgba(ACCENT, 0.7), 1.0);
    } else {
        p.fill_round(b, radius, rgba(if hovered { CARD_HOVER } else { CARD }, 1.0));
        p.stroke_round(inset, radius, rgba(BORDER, 1.0), 1.0);
    }
}
