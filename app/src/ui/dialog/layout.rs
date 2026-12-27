//! Where the parts of each dialog go.

use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

use crate::platform::gfx::rect;
use crate::strings as s;

use super::{AUTHOR, By, COLORS, Dest, Dialog, Form, Hit, Input, Label, PAD, RACES, Rects, Style, What};

impl Dialog {
    /// Lays the dialog out in the middle of a `width` × `height` window.
    pub(crate) fn layout(&mut self, width: f32, height: f32) {
        let mut r = Rects::default();
        let dw = self.width();
        let (x0, x1) = (PAD, dw - PAD);
        let mut y = PAD;
        let t = s::tr();
        let label =
            |r: &mut Rects, text: &str, b: D2D_RECT_F, st: Style| r.labels.push(Label { text: text.to_owned(), rect: b, style: st });
        match &self.form {
            Form::Save(f) => {
                label(&mut r, t.save_title, rect(x0, y, x1, y + 28.0), Style::Title);
                y += 44.0;
                if !f.players.is_empty() {
                    label(&mut r, t.save_what, rect(x0, y, x1, y + 18.0), Style::Section);
                    y += 24.0;
                    let mut opts: Vec<What> = (0..f.players.len()).map(What::Player).collect();
                    if f.players.len() == 2 {
                        opts.push(What::Both);
                    }
                    // Two chips a row.
                    let cw = (x1 - x0 - 8.0) / 2.0;
                    for (k, w) in opts.into_iter().enumerate() {
                        let (cx, cy) = (x0 + (k % 2) as f32 * (cw + 8.0), y + (k / 2) as f32 * 40.0);
                        r.hits.push((Hit::What(w), rect(cx, cy, cx + cw, cy + 32.0)));
                    }
                    let n = f.players.len() + usize::from(f.players.len() == 2);
                    y += n.div_ceil(2) as f32 * 40.0 + 10.0;
                }
                label(&mut r, t.save_where, rect(x0, y, x1, y + 18.0), Style::Section);
                y += 24.0;
                for d in [Dest::Pc, Dest::Study, Dest::Mine] {
                    r.hits.push((Hit::Dest(d), rect(x0, y, x1, y + 48.0)));
                    y += 54.0;
                    if d == Dest::Study && f.study.is_some() {
                        // The study's folders, as chips under it.
                        let mut cx = x0 + 30.0;
                        for (k, name) in f.folders.iter().enumerate() {
                            let text = if name.is_empty() { t.save_study_root.to_owned() } else { name.clone() };
                            let w = (text.chars().count() as f32 * 7.5 + 26.0).clamp(54.0, x1 - x0 - 30.0);
                            if cx + w > x1 {
                                cx = x0 + 30.0;
                                y += 34.0;
                            }
                            r.hits.push((Hit::Folder(k), rect(cx, y, cx + w, y + 28.0)));
                            cx += w + 6.0;
                        }
                        y += 40.0;
                    }
                }
                y += 4.0;
                label(&mut r, t.save_name, rect(x0, y, x1, y + 18.0), Style::Section);
                y += 24.0;
                r.hits.push((Hit::Input(Input::Name), rect(x0, y, x1, y + 32.0)));
                y += 50.0;
            }
            Form::Players(f) => {
                let title = if f.adding { t.addp_title } else { t.newbo_title };
                label(&mut r, title, rect(x0, y, x1, y + 28.0), Style::Title);
                y += 40.0;
                let note = if f.adding { t.addp_note } else { t.newbo_note };
                label(&mut r, note, rect(x0, y, x1, y + 36.0), Style::Note);
                y += 46.0;
                if !f.adding {
                    let cw = (x1 - x0 - 8.0) / 2.0;
                    r.hits.push((Hit::Two(false), rect(x0, y, x0 + cw, y + 32.0)));
                    r.hits.push((Hit::Two(true), rect(x0 + cw + 8.0, y, x1, y + 32.0)));
                    y += 48.0;
                }
                let shown: Vec<usize> = if f.adding {
                    vec![1]
                } else if f.two {
                    vec![0, 1]
                } else {
                    vec![0]
                };
                for k in shown {
                    let head = if f.adding { t.addp_player.to_owned() } else { s::player_n(k + 1) };
                    label(&mut r, &head, rect(x0, y, x1, y + 18.0), Style::Section);
                    y += 26.0;
                    let lw = 70.0;
                    label(&mut r, t.form_name, rect(x0, y + 6.0, x0 + lw, y + 26.0), Style::Label);
                    r.hits.push((Hit::Input(Input::Player(k)), rect(x0 + lw, y, x1, y + 32.0)));
                    y += 40.0;
                    label(&mut r, t.form_race, rect(x0, y + 6.0, x0 + lw, y + 26.0), Style::Label);
                    let rw = (x1 - x0 - lw - 12.0) / 3.0;
                    for (j, race) in RACES.into_iter().enumerate() {
                        let cx = x0 + lw + j as f32 * (rw + 6.0);
                        r.hits.push((Hit::Race(k, race), rect(cx, y, cx + rw, y + 30.0)));
                    }
                    y += 38.0;
                    label(&mut r, t.form_color, rect(x0, y + 6.0, x0 + lw, y + 26.0), Style::Label);
                    // The game's 16 colours, in two rows.
                    for (j, c) in COLORS.into_iter().enumerate() {
                        let (cx, cy) = (x0 + lw + (j % 8) as f32 * 34.0, y + (j / 8) as f32 * 32.0);
                        r.hits.push((Hit::Color(k, c), rect(cx, cy, cx + 28.0, cy + 28.0)));
                    }
                    y += 76.0;
                }
                y += 6.0;
            }
            Form::Color(f) => {
                label(&mut r, &crate::i18n::fill(t.color_title, &[&f.name]), rect(x0, y, x1, y + 28.0), Style::Title);
                y += 48.0;
                // The game's 16 colours, two rows of eight.
                let side = ((x1 - x0) - 7.0 * 10.0) / 8.0;
                for (j, c) in COLORS.into_iter().enumerate() {
                    let (cx, cy) = (x0 + (j % 8) as f32 * (side + 10.0), y + (j / 8) as f32 * (side + 10.0));
                    r.hits.push((Hit::Swatch(c), rect(cx, cy, cx + side, cy + side)));
                }
                y += 2.0 * (side + 10.0) + 16.0;
            }
            Form::About => {
                // The icon, the name and the version, centred; then the links.
                r.icon = Some(rect(f32::midpoint(x0, x1) - 36.0, y, f32::midpoint(x0, x1) + 36.0, y + 72.0));
                y += 84.0;
                label(&mut r, crate::strings::APP_NAME, rect(x0, y, x1, y + 30.0), Style::Hero);
                y += 32.0;
                label(&mut r, &crate::i18n::fill(t.about_version, &[&env!("CARGO_PKG_VERSION")]), rect(x0, y, x1, y + 18.0), Style::Center);
                y += 30.0;
                label(&mut r, t.about_desc, rect(x0 + 20.0, y, x1 - 20.0, y + 36.0), Style::Center);
                y += 50.0;
                for k in 0..2 {
                    r.hits.push((Hit::Link(k), rect(x0, y, x1, y + 48.0)));
                    y += 56.0;
                }
                y += 6.0;
                label(&mut r, &crate::i18n::fill(t.about_by, &[&AUTHOR]), rect(x0, y, x1, y + 18.0), Style::Center);
                y += 20.0;
                label(&mut r, t.about_license, rect(x0, y, x1, y + 18.0), Style::Center);
                y += 34.0;
            }
            Form::Confirm(name) => {
                label(&mut r, t.confirm_title, rect(x0, y, x1, y + 28.0), Style::Title);
                y += 48.0;
                label(&mut r, &s::save_changes(name), rect(x0, y, x1, y + 40.0), Style::Body);
                y += 52.0;
            }
            Form::Shortcuts => {
                label(&mut r, t.shortcuts_title, rect(x0, y, x1, y + 28.0), Style::Title);
                y += 48.0;
                // Groups of the text (split at blank lines): the first in the
                // left column, the others in the right one.
                let groups: Vec<Vec<(&str, &str)>> = t
                    .shortcuts_text
                    .split("\n\n")
                    .map(|g| g.lines().filter_map(|l| l.trim().split_once("    ")).map(|(k, d)| (k.trim(), d.trim())).collect())
                    .collect();
                let names: Vec<&str> = t.shortcuts_groups.split('|').collect();
                let col_w = (x1 - x0 - 30.0) / 2.0;
                let top = y;
                let mut bottom: f32 = y;
                let mut cy = [top, top];
                for (gi, group) in groups.iter().enumerate() {
                    let c = usize::from(gi > 0);
                    let cx = x0 + c as f32 * (col_w + 30.0);
                    let mut yy = cy[c];
                    label(&mut r, names.get(gi).copied().unwrap_or(""), rect(cx, yy, cx + col_w, yy + 18.0), Style::Section);
                    yy += 26.0;
                    for (keys, what) in group {
                        // Each key a keycap: "Ctrl+Z, Ctrl+Y", "W U B", "+  −  0".
                        let caps: Vec<&str> = if keys.contains(", ") {
                            keys.split(", ").collect()
                        } else if keys.contains("  ") {
                            keys.split("  ").map(str::trim).filter(|k| !k.is_empty()).collect()
                        } else if keys.split(' ').all(|k| k.chars().count() == 1) {
                            keys.split(' ').collect()
                        } else {
                            vec![*keys]
                        };
                        let mut kx = cx;
                        let mut ky = yy;
                        let key_w = 150.0;
                        for cap in caps {
                            let w = cap.chars().count() as f32 * 7.0 + 14.0;
                            if kx + w > cx + key_w && kx > cx {
                                kx = cx;
                                ky += 26.0;
                            }
                            label(&mut r, cap, rect(kx, ky, kx + w, ky + 22.0), Style::Key);
                            kx += w + 4.0;
                        }
                        let lines = (what.chars().count() as f32 * 7.6 / (col_w - key_w - 10.0)).ceil().max(1.0);
                        let h = (lines * 18.0).max(ky - yy + 22.0);
                        label(&mut r, what, rect(cx + key_w + 10.0, yy + 2.0, cx + col_w, yy + h + 2.0), Style::Body);
                        yy += h + 10.0;
                    }
                    cy[c] = yy + 12.0;
                    bottom = bottom.max(cy[c]);
                }
                y = bottom;
            }
            Form::Range(f) => {
                label(&mut r, if f.print { t.print_title } else { t.range_title }, rect(x0, y, x1, y + 28.0), Style::Title);
                y += 40.0;
                label(&mut r, if f.print { t.print_note } else { t.range_note }, rect(x0, y, x1, y + 36.0), Style::Note);
                y += 46.0;
                if f.print && f.players.len() > 1 {
                    label(&mut r, t.print_whose, rect(x0, y, x1, y + 18.0), Style::Section);
                    y += 24.0;
                    let mut opts: Vec<What> = (0..f.players.len()).map(What::Player).collect();
                    opts.push(What::Both);
                    let cw = (x1 - x0 - 8.0) / 2.0;
                    for (k, w) in opts.iter().enumerate() {
                        let (cx, cy) = (x0 + (k % 2) as f32 * (cw + 8.0), y + (k / 2) as f32 * 40.0);
                        r.hits.push((Hit::What(*w), rect(cx, cy, cx + cw, cy + 32.0)));
                    }
                    y += opts.len().div_ceil(2) as f32 * 40.0 + 10.0;
                }
                if f.variations.is_some() {
                    label(&mut r, t.print_lines, rect(x0, y, x1, y + 18.0), Style::Section);
                    y += 24.0;
                    let cw = (x1 - x0 - 8.0) / 2.0;
                    r.hits.push((Hit::AllVariations(false), rect(x0, y, x0 + cw, y + 32.0)));
                    r.hits.push((Hit::AllVariations(true), rect(x0 + cw + 8.0, y, x1, y + 32.0)));
                    y += 46.0;
                }
                label(&mut r, t.range_upto, rect(x0, y, x1, y + 18.0), Style::Section);
                y += 24.0;
                let iw = 90.0;
                for b in [By::End, By::Time, By::Steps] {
                    // The text box first: a click on it must reach it, not the row under it.
                    match b {
                        By::Time => r.hits.push((Hit::Input(Input::Time), rect(x1 - iw - 8.0, y + 4.0, x1 - 8.0, y + 36.0))),
                        By::Steps => r.hits.push((Hit::Input(Input::Steps), rect(x1 - iw - 8.0, y + 4.0, x1 - 8.0, y + 36.0))),
                        By::End => {}
                    }
                    r.hits.push((Hit::By(b), rect(x0, y, x1, y + 40.0)));
                    y += 46.0;
                }
                y += 10.0;
            }
        }
        // Buttons, bottom right.
        let ok_w = 130.0;
        r.hits.push((Hit::Ok, rect(x1 - ok_w, y, x1, y + 34.0)));
        if matches!(self.form, Form::Confirm(_)) {
            // Yes, No, Cancel.
            let bw = 110.0;
            r.hits.push((Hit::No, rect(x1 - ok_w - 10.0 - bw, y, x1 - ok_w - 10.0, y + 34.0)));
            r.hits.push((Hit::Cancel, rect(x1 - ok_w - 20.0 - 2.0 * bw, y, x1 - ok_w - 20.0 - bw, y + 34.0)));
        } else if !matches!(self.form, Form::About | Form::Shortcuts) {
            r.hits.push((Hit::Cancel, rect(x1 - ok_w - 10.0 - 120.0, y, x1 - ok_w - 10.0, y + 34.0)));
        }
        y += 34.0 + PAD;

        // Centred in the window (at the top if it does not fit).
        let h = y;
        let left = ((width - dw) / 2.0).max(8.0).round();
        let top = ((height - h) / 2.0).max(8.0).round();
        let shift = |b: &mut D2D_RECT_F| {
            b.left += left;
            b.right += left;
            b.top += top;
            b.bottom += top;
        };
        for (_, b) in &mut r.hits {
            shift(b);
        }
        for l in &mut r.labels {
            shift(&mut l.rect);
        }
        if let Some(b) = &mut r.icon {
            shift(b);
        }
        r.panel = rect(left, top, left + dw, top + h);
        self.rects = r;
    }
}
