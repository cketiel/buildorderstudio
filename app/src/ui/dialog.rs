//! Dialogs drawn inside the window, centred over it and over a dimmed
//! background: saving a build order (what, where and under which name), and
//! the players of a new build order (or the opponent added to one).
//!
//! They open where the user is looking, whatever button opened them, and
//! hold everything the choice needs on one page.

use replay::header::Race;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY;

use crate::platform::gfx::{Gfx, Painter, rect, rgba};
use crate::strings as s;
use crate::ui::editor::{Editor, Field, KeyResult};
use crate::ui::theme::*;

/// Width of a dialog, in logical pixels.
const W: f32 = 500.0;
const PAD: f32 = 24.0;
/// Races offered, in menu order.
pub const RACES: [Race; 3] = [Race::Protoss, Race::Terran, Race::Zerg];
/// Colours offered (the game's first eight slot colours, palette indices).
pub const COLORS: [u32; 8] = [0, 1, 2, 3, 4, 5, 6, 7];

/// Where a build order is saved.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dest {
    /// A folder of the PC, chosen next in the system's Save dialog.
    Pc,
    /// A folder of the open study.
    Study,
    /// The user's own database.
    Mine,
}

/// Whose build order is saved from a replay.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What {
    Player(usize),
    Both,
}

pub struct SaveForm {
    /// Players of a replay (name, race, colour); empty for a `.bo`.
    pub players: Vec<(String, Race, u32)>,
    pub what: What,
    pub dest: Dest,
    /// Title of the open study, if one is open.
    pub study: Option<String>,
    pub folders: Vec<String>,
    pub folder: usize,
    pub name: String,
    /// Names suggested for each player, then for both.
    pub suggestions: Vec<String>,
    /// The user typed a name: choosing whose build order no longer changes it.
    pub name_edited: bool,
    /// Matchup of the build order, for the database line.
    pub matchup: String,
}

impl SaveForm {
    fn suggestion(&self) -> Option<&String> {
        let i = match self.what {
            What::Player(i) => i,
            What::Both => self.players.len(),
        };
        self.suggestions.get(i)
    }
}

/// A player of the players dialog.
#[derive(Clone, Debug)]
pub struct PlayerSpec {
    pub name: String,
    pub race: Race,
    pub color: u32,
    /// The name is the generic one ("Protoss X"): it follows the race.
    pub auto: bool,
}

impl PlayerSpec {
    pub fn new(race: Race, color: u32) -> Self {
        Self { name: buildorder::bo::generic_player(race), race, color, auto: true }
    }
}

pub struct PlayersForm {
    /// Adding the opponent to an open build order (only the second player).
    pub adding: bool,
    /// The build order has two players.
    pub two: bool,
    pub p: [PlayerSpec; 2],
    /// Folder of the open study the new build order goes into, if any.
    pub folder: Option<String>,
}

/// What the view (or the printed page) runs up to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum By {
    End,
    Time,
    Steps,
}

/// How far to show a build order: to the end, up to a time or the first
/// steps, one or the other so they never contradict each other. For the
/// print view, also whose build order.
pub struct RangeForm {
    pub print: bool,
    /// Players (name, race, colour), offered when there are several.
    pub players: Vec<(String, Race, u32)>,
    pub what: What,
    pub by: By,
    /// Game seconds.
    pub time: u32,
    pub steps: u32,
    /// Frames of the steps the view shows of each player, without limits:
    /// what the other choice works out to is counted from them.
    pub frames: Vec<Vec<u32>>,
}

impl RangeForm {
    fn chosen(&self, i: usize) -> bool {
        match self.what {
            What::Both => true,
            What::Player(k) => k == i,
        }
    }

    /// Steps of each chosen player up to the time.
    pub fn steps_at(&self, seconds: u32) -> Vec<(usize, usize)> {
        let last = seconds * 1000 / replay::build_order::MS_PER_FRAME;
        (0..self.frames.len()).filter(|&i| self.chosen(i)).map(|i| (i, self.frames[i].iter().filter(|&&f| f <= last).count())).collect()
    }

    /// Frame of the last chosen step within the first `n`.
    pub fn time_of(&self, n: u32) -> Option<u32> {
        (0..self.frames.len()).filter(|&i| self.chosen(i)).filter_map(|i| self.frames[i].iter().take(n as usize).next_back().copied()).max()
    }
}

pub enum Form {
    Save(SaveForm),
    Players(PlayersForm),
    Range(RangeForm),
}

/// A text box of a dialog.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Input {
    Name,
    Player(usize),
    Time,
    Steps,
}

/// What is under the pointer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit {
    What(What),
    Dest(Dest),
    Folder(usize),
    Input(Input),
    Two(bool),
    Race(usize, Race),
    Color(usize, u32),
    By(By),
    Ok,
    Cancel,
    Panel,
}

/// What a click or a key did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    None,
    Cancel,
    Ok,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Title,
    Section,
    Note,
    Label,
}

#[derive(Default)]
pub struct Rects {
    pub panel: D2D_RECT_F,
    pub hits: Vec<(Hit, D2D_RECT_F)>,
    labels: Vec<(String, D2D_RECT_F, StyleBox)>,
}

#[derive(Clone, Copy)]
struct StyleBox(Style);

pub struct Dialog {
    pub form: Form,
    /// The text box being typed into, and its text.
    pub typing: Option<Input>,
    pub input: Editor,
    pub rects: Rects,
}

impl Dialog {
    pub fn new(form: Form) -> Self {
        Self { form, typing: None, input: Editor::default(), rects: Rects::default() }
    }

    fn text_of(&self, i: Input) -> String {
        match (&self.form, i) {
            (Form::Save(f), Input::Name) => f.name.clone(),
            (Form::Players(f), Input::Player(k)) => f.p[k].name.clone(),
            (Form::Range(f), Input::Time) => format!("{}:{:02}", f.time / 60, f.time % 60),
            (Form::Range(f), Input::Steps) => f.steps.to_string(),
            _ => String::new(),
        }
    }

    /// Keeps what was typed in the text box being edited.
    pub fn commit(&mut self) {
        let Some(i) = self.typing.take() else { return };
        let text = self.input.text.trim().to_owned();
        self.input.end();
        match (&mut self.form, i) {
            (Form::Save(f), Input::Name) => {
                if Some(&text) != f.suggestion() {
                    f.name_edited = true;
                }
                if !text.is_empty() {
                    f.name = text;
                }
            }
            (Form::Players(f), Input::Player(k)) => {
                let p = &mut f.p[k];
                if text.is_empty() {
                    p.name = buildorder::bo::generic_player(p.race);
                    p.auto = true;
                } else if text != p.name {
                    p.name = text;
                    p.auto = false;
                }
            }
            (Form::Range(f), Input::Time) => {
                if let Some(t) = parse_time(&text).filter(|&t| t > 0) {
                    f.time = t;
                }
            }
            (Form::Range(f), Input::Steps) => {
                if let Some(n) = text.parse::<u32>().ok().filter(|&n| n > 0) {
                    f.steps = n.min(999);
                }
            }
            _ => {}
        }
    }

    fn begin(&mut self, g: &Gfx, i: Input, x: Option<f32>) {
        self.commit();
        self.typing = Some(i);
        self.input.begin(Field::Title, self.text_of(i));
        if let (Some(x), Some(b)) = (x, self.rect_of(Hit::Input(i))) {
            self.input.click(g, b, x, false);
        }
    }

    fn rect_of(&self, h: Hit) -> Option<D2D_RECT_F> {
        self.rects.hits.iter().find(|(x, _)| *x == h).map(|(_, b)| *b)
    }

    fn inputs(&self) -> Vec<Input> {
        self.rects.hits.iter().filter_map(|(h, _)| if let Hit::Input(i) = h { Some(*i) } else { None }).collect()
    }

    /// A click on a part of the dialog.
    pub fn click(&mut self, g: &Gfx, h: Hit, x: f32) -> Outcome {
        if let Hit::Input(i) = h {
            // Clicking a time or a count chooses it.
            if let Form::Range(f) = &mut self.form {
                match i {
                    Input::Time => f.by = By::Time,
                    Input::Steps => f.by = By::Steps,
                    _ => {}
                }
            }
            if self.typing == Some(i) {
                if let Some(b) = self.rect_of(h) {
                    self.input.click(g, b, x, false);
                }
            } else {
                self.begin(g, i, Some(x));
            }
            return Outcome::None;
        }
        self.commit();
        match (&mut self.form, h) {
            (_, Hit::Ok) => return Outcome::Ok,
            (_, Hit::Cancel) => return Outcome::Cancel,
            (Form::Save(f), Hit::What(w)) => {
                f.what = w;
                if !f.name_edited
                    && let Some(n) = f.suggestion()
                {
                    f.name = n.clone();
                }
            }
            (Form::Save(f), Hit::Dest(d)) => {
                if d != Dest::Study || f.study.is_some() {
                    f.dest = d;
                }
            }
            (Form::Save(f), Hit::Folder(k)) => {
                f.dest = Dest::Study;
                f.folder = k;
            }
            (Form::Players(f), Hit::Two(two)) => f.two = two,
            (Form::Range(f), Hit::What(w)) => f.what = w,
            (Form::Range(f), Hit::By(b)) => {
                f.by = b;
                let input = match b {
                    By::Time => Some(Input::Time),
                    By::Steps => Some(Input::Steps),
                    By::End => None,
                };
                if let Some(i) = input {
                    // Ready to type over: the whole value is selected.
                    self.begin(g, i, None);
                    self.input.anchor = 0;
                    self.input.caret = self.input.text.len();
                }
                return Outcome::None;
            }
            (Form::Players(f), Hit::Race(k, r)) => {
                let p = &mut f.p[k];
                p.race = r;
                if p.auto {
                    p.name = buildorder::bo::generic_player(r);
                }
            }
            (Form::Players(f), Hit::Color(k, c)) => {
                f.p[k].color = c;
                // The two players never share a colour.
                let other = 1 - k;
                if f.p[other].color == c {
                    f.p[other].color = COLORS.into_iter().find(|&x| x != c).unwrap_or(0);
                }
            }
            _ => {}
        }
        Outcome::None
    }

    /// A key. Enter confirms, Escape leaves the text box or the dialog.
    pub fn key(&mut self, g: &Gfx, key: VIRTUAL_KEY, ctrl: bool, shift: bool) -> Outcome {
        use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_RETURN, VK_TAB};
        if self.typing.is_some() {
            match self.input.on_key(key, ctrl, shift) {
                KeyResult::Commit => {
                    self.commit();
                    return Outcome::Ok;
                }
                KeyResult::Cancel => {
                    self.typing = None;
                    self.input.end();
                }
                KeyResult::Next => self.next_input(g),
                KeyResult::Handled | KeyResult::Ignored => {}
            }
            return Outcome::None;
        }
        match key {
            VK_ESCAPE => Outcome::Cancel,
            VK_RETURN => Outcome::Ok,
            VK_TAB => {
                self.next_input(g);
                Outcome::None
            }
            _ => Outcome::None,
        }
    }

    fn next_input(&mut self, g: &Gfx) {
        let all = self.inputs();
        if all.is_empty() {
            return;
        }
        let k = self.typing.and_then(|t| all.iter().position(|&i| i == t)).map_or(0, |k| (k + 1) % all.len());
        self.begin(g, all[k], None);
    }

    pub fn on_char(&mut self, c: char) {
        match self.typing {
            // A count takes digits only; a time, digits and one colon (m:ss).
            Some(Input::Steps) if !c.is_ascii_digit() || (self.input.text.len() >= 3 && !self.input_selected()) => {}
            Some(Input::Time) if !(c.is_ascii_digit() || c == ':') => {}
            Some(Input::Time) if c == ':' && self.input.text.contains(':') && !self.input_selected() => {}
            Some(_) => self.input.on_char(c),
            None => {}
        }
    }

    fn input_selected(&self) -> bool {
        self.input.anchor != self.input.caret
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        let inside = |b: &D2D_RECT_F| x >= b.left && x < b.right && y >= b.top && y < b.bottom;
        if !inside(&self.rects.panel) {
            return None;
        }
        Some(self.rects.hits.iter().find(|(_, b)| inside(b)).map_or(Hit::Panel, |(h, _)| *h))
    }

    /// Lays the dialog out in the middle of a `width` × `height` window.
    pub fn layout(&mut self, width: f32, height: f32) {
        let mut r = Rects::default();
        let (x0, x1) = (PAD, W - PAD);
        let mut y = PAD;
        let t = s::tr();
        let label = |r: &mut Rects, text: &str, b: D2D_RECT_F, st: Style| r.labels.push((text.to_owned(), b, StyleBox(st)));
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
                    for (j, c) in COLORS.into_iter().enumerate() {
                        let cx = x0 + lw + j as f32 * 34.0;
                        r.hits.push((Hit::Color(k, c), rect(cx, y, cx + 28.0, y + 28.0)));
                    }
                    y += 44.0;
                }
                y += 6.0;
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
        r.hits.push((Hit::Cancel, rect(x1 - ok_w - 10.0 - 110.0, y, x1 - ok_w - 10.0, y + 34.0)));
        y += 34.0 + PAD;

        // Centred in the window (at the top if it does not fit).
        let h = y;
        let left = ((width - W) / 2.0).max(8.0).round();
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
        for (_, b, _) in &mut r.labels {
            shift(b);
        }
        r.panel = rect(left, top, left + W, top + h);
        self.rects = r;
    }

    /// Draws the dialog over a dimmed window.
    pub fn paint(&self, p: &Painter, g: &Gfx, width: f32, height: f32, hover: Option<Hit>) {
        let f = &g.fonts;
        let t = s::tr();
        p.fill(rect(0.0, 0.0, width, height), rgba(SHADOW, 0.55));
        let pr = self.rects.panel;
        p.fill_round(rect(pr.left - 3.0, pr.top - 1.0, pr.right + 3.0, pr.bottom + 8.0), 12.0, rgba(SHADOW, 0.3));
        p.fill_round(pr, 10.0, rgba(PANEL, 1.0));
        p.stroke_round(rect(pr.left + 0.5, pr.top + 0.5, pr.right - 0.5, pr.bottom - 0.5), 10.0, rgba(BORDER, 1.0), 1.0);
        for (text, b, st) in &self.rects.labels {
            match st.0 {
                Style::Title => p.text(text, &f.title, *b, rgba(TEXT, 1.0)),
                Style::Section => p.text(text, &f.section, *b, rgba(MUTED, 1.0)),
                Style::Label => p.text(text, &f.small, *b, rgba(MUTED, 1.0)),
                Style::Note => crate::ui::shell::paint_wrapped_in(p, g, text, *b, &f.small, MUTED),
            }
        }
        // Text boxes last, over the rows they sit on.
        let mut hits = self.rects.hits.clone();
        hits.sort_by_key(|(h, _)| matches!(h, Hit::Input(_)));
        for &(h, b) in &hits {
            let on = hover == Some(h);
            match (&self.form, h) {
                (Form::Save(form), Hit::What(w)) => {
                    let (name, race, color) = match w {
                        What::Player(i) => {
                            let (n, r, c) = &form.players[i];
                            (n.clone(), crate::ui::shell::race_name(*r).to_owned(), Some(*c))
                        }
                        What::Both => (t.save_both.to_owned(), String::new(), None),
                    };
                    chip(p, b, form.what == w, on, 8.0);
                    let mut x = b.left + 12.0;
                    match color {
                        Some(c) => p.circle(x + 4.0, (b.top + b.bottom) / 2.0, 4.5, rgba(c, 1.0)),
                        None => {
                            for (k, (_, _, c)) in form.players.iter().enumerate() {
                                p.circle(x + 4.0 + k as f32 * 7.0, (b.top + b.bottom) / 2.0, 4.5, rgba(*c, 1.0));
                            }
                            x += 7.0;
                        }
                    }
                    x += 16.0;
                    let rw = g.measure(&race, &f.small);
                    p.text(&name, &f.bold, rect(x, b.top, b.right - rw - 18.0, b.bottom), rgba(TEXT, 1.0));
                    p.text(&race, &f.small_right, rect(b.right - rw - 12.0, b.top, b.right - 12.0, b.bottom), rgba(MUTED, 1.0));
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
                    crate::ui::view::centered(p, g, crate::ui::shell::race_name(race), &f.body, b, rgba(TEXT, 1.0));
                }
                (Form::Players(form), Hit::Color(k, c)) => {
                    let (cx, cy) = ((b.left + b.right) / 2.0, (b.top + b.bottom) / 2.0);
                    if form.p[k].color == c {
                        p.ring(cx, cy, 13.0, rgba(TEXT, 1.0), 2.0);
                    } else if on {
                        p.ring(cx, cy, 13.0, rgba(MUTED, 1.0), 1.0);
                    }
                    p.circle(cx, cy, 9.5, rgba(player_color(Some(c)), 1.0));
                }
                (Form::Range(form), Hit::What(w)) => {
                    let (name, race, color) = match w {
                        What::Player(i) => {
                            let (n, r, c) = &form.players[i];
                            (n.clone(), crate::ui::shell::race_name(*r).to_owned(), Some(*c))
                        }
                        What::Both => (t.print_all.to_owned(), String::new(), None),
                    };
                    chip(p, b, form.what == w, on, 8.0);
                    let mut x = b.left + 12.0;
                    match color {
                        Some(c) => p.circle(x + 4.0, (b.top + b.bottom) / 2.0, 4.5, rgba(c, 1.0)),
                        None => {
                            for (k, (_, _, c)) in form.players.iter().enumerate() {
                                p.circle(x + 4.0 + k as f32 * 7.0, (b.top + b.bottom) / 2.0, 4.5, rgba(*c, 1.0));
                            }
                            x += 7.0 * (form.players.len().max(1) - 1) as f32;
                        }
                    }
                    x += 16.0;
                    let rw = g.measure(&race, &f.small);
                    p.text(&name, &f.bold, rect(x, b.top, b.right - rw - 18.0, b.bottom), rgba(TEXT, 1.0));
                    p.text(&race, &f.small_right, rect(b.right - rw - 12.0, b.top, b.right - 12.0, b.bottom), rgba(MUTED, 1.0));
                }
                (Form::Range(form), Hit::By(by)) => {
                    let selected = form.by == by;
                    chip(p, b, selected, on, 8.0);
                    let cy = (b.top + b.bottom) / 2.0;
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
                    p.fill_round(b, 6.0, rgba(ACCENT, if on { 1.0 } else { 0.85 }));
                    let text = match &self.form {
                        Form::Save(form) if form.dest == Dest::Pc => t.btn_choose_folder,
                        Form::Save(_) => t.btn_save,
                        Form::Players(form) if form.adding => t.btn_add,
                        Form::Players(_) => t.btn_create,
                        Form::Range(form) if form.print => t.btn_print,
                        Form::Range(_) => t.btn_apply,
                    };
                    crate::ui::view::centered(p, g, text, &f.bold, b, rgba(BG, 1.0));
                }
                (_, Hit::Cancel) => {
                    chip(p, b, false, on, 6.0);
                    crate::ui::view::centered(p, g, t.btn_cancel, &f.body, b, rgba(TEXT, 1.0));
                }
                _ => {}
            }
        }
    }

    fn paint_input(&self, p: &Painter, g: &Gfx, b: D2D_RECT_F, i: Input, hovered: bool) {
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

/// A game time typed as `m:ss` (or whole minutes), in seconds.
pub fn parse_time(text: &str) -> Option<u32> {
    let text = text.trim();
    match text.split_once(':') {
        Some((m, s)) => {
            let (m, s) = (m.trim().parse::<u32>().ok()?, s.trim().parse::<u32>().ok()?);
            (s < 60).then_some(m * 60 + s)
        }
        None => text.parse::<u32>().ok().map(|m| m * 60),
    }
}

/// A choice button: lit when selected.
fn chip(p: &Painter, b: D2D_RECT_F, selected: bool, hovered: bool, radius: f32) {
    let inset = rect(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5);
    if selected {
        p.fill_round(b, radius, rgba(ACCENT, if hovered { 0.26 } else { 0.16 }));
        p.stroke_round(inset, radius, rgba(ACCENT, 0.7), 1.0);
    } else {
        p.fill_round(b, radius, rgba(if hovered { CARD_HOVER } else { CARD }, 1.0));
        p.stroke_round(inset, radius, rgba(BORDER, 1.0), 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_parse() {
        assert_eq!(parse_time("5:15"), Some(315));
        assert_eq!(parse_time(" 6 "), Some(360));
        assert_eq!(parse_time("0:59"), Some(59));
        assert_eq!(parse_time("5:75"), None);
        assert_eq!(parse_time("abc"), None);
    }

    #[test]
    fn range_counts_follow_each_other() {
        // Steps at 0:10, 0:20 … in frames (24 frames ≈ 1 s).
        let frames: Vec<u32> = (1..=10).map(|k| k * 240).collect();
        let f = RangeForm { print: false, players: Vec::new(), what: What::Both, by: By::Time, time: 35, steps: 3, frames: vec![frames] };
        assert_eq!(f.steps_at(35), vec![(0, 3)]);
        assert_eq!(f.time_of(3), Some(720));
    }
}
