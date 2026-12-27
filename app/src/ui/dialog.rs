//! Dialogs drawn inside the window, centred over it and over a dimmed
//! background: saving a build order (what, where and under which name), and
//! the players of a new build order (or the opponent added to one).
//!
//! They open where the user is looking, whatever button opened them, and
//! hold everything the choice needs on one page.
//!
//! | Module | Purpose |
//! | --- | --- |
//! | `layout` | Where the parts of each dialog go |
//! | `paint` | Drawing the dialogs |

mod layout;
mod paint;

use replay::header::Race;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY;

use crate::platform::gfx::Gfx;
use crate::ui::editor::{Editor, Field, KeyResult};
use crate::ui::view::PlayerLabel;

/// Width of a dialog, in logical pixels.
const W: f32 = 500.0;
const PAD: f32 = 24.0;
/// Races offered, in menu order.
pub(crate) const RACES: [Race; 3] = [Race::Protoss, Race::Terran, Race::Zerg];
/// Colours offered (the game's first eight slot colours, palette indices).
/// Every player colour of the game.
pub(crate) const COLORS: [u32; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

/// Where a build order is saved.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Dest {
    /// A folder of the PC, chosen next in the system's Save dialog.
    Pc,
    /// A folder of the open study.
    Study,
    /// The user's own database.
    Mine,
}

/// Whose build order is saved from a replay.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum What {
    Player(usize),
    Both,
}

pub(crate) struct SaveForm {
    /// Players of a replay (name, race, colour); empty for a `.bo`.
    pub players: Vec<PlayerLabel>,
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
    fn suggestion(&self) -> Option<&str> {
        let i = match self.what {
            What::Player(i) => i,
            What::Both => self.players.len(),
        };
        self.suggestions.get(i).map(String::as_str)
    }
}

/// A player of the players dialog.
#[derive(Clone, Debug)]
pub(crate) struct PlayerSpec {
    pub name: String,
    pub race: Race,
    pub color: u32,
    /// The name is the generic one ("Protoss X"): it follows the race.
    pub auto: bool,
}

impl PlayerSpec {
    pub(crate) fn new(race: Race, color: u32) -> Self {
        Self { name: buildorder::bo::generic_player(race), race, color, auto: true }
    }
}

pub(crate) struct PlayersForm {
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
pub(crate) enum By {
    End,
    Time,
    Steps,
}

/// How far to show a build order: to the end, up to a time or the first
/// steps, one or the other so they never contradict each other. For the
/// print view, also whose build order.
pub(crate) struct RangeForm {
    pub print: bool,
    /// Players (name, race, colour), offered when there are several.
    pub players: Vec<PlayerLabel>,
    pub what: What,
    /// Printing the main line of a build order with variations: whether
    /// they are printed too (`None` when there is no such choice).
    pub variations: Option<bool>,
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
    pub(crate) fn steps_at(&self, seconds: u32) -> Vec<(usize, usize)> {
        let last = seconds * 1000 / replay::build_order::MS_PER_FRAME;
        (0..self.frames.len()).filter(|&i| self.chosen(i)).map(|i| (i, self.frames[i].iter().filter(|&&f| f <= last).count())).collect()
    }

    /// Frame of the last chosen step within the first `n`.
    pub(crate) fn time_of(&self, n: u32) -> Option<u32> {
        (0..self.frames.len()).filter(|&i| self.chosen(i)).filter_map(|i| self.frames[i].iter().take(n as usize).next_back().copied()).max()
    }
}

pub(crate) enum Form {
    Save(SaveForm),
    Players(PlayersForm),
    Range(RangeForm),
    Color(ColorForm),
    About,
    Shortcuts,
    /// Save the changes of a build order before closing it?
    Confirm(String),
}

/// The About box's links: the repository and the e-mail address.
const REPO_URL: &str = "https://github.com/cketiel/buildorderstudio";
const EMAIL: &str = "cketielbr@gmail.com";
const AUTHOR: &str = "Roger Rodriguez Navarro";
/// The GitHub mark (Octicons, MIT), 48 × 48 alpha.
const GITHUB_MARK: &[u8] = include_bytes!("../../../assets/icons/github-mark.a8");

/// A player's colour, chosen among the game's.
pub(crate) struct ColorForm {
    /// The player in the viewer.
    pub player: usize,
    pub name: String,
    pub race: Race,
    pub color: u32,
}

/// A text box of a dialog.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Input {
    Name,
    Player(usize),
    Time,
    Steps,
}

/// What is under the pointer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Hit {
    What(What),
    Dest(Dest),
    Folder(usize),
    Input(Input),
    Two(bool),
    /// Print the variations too, or only the main line.
    AllVariations(bool),
    Race(usize, Race),
    Color(usize, u32),
    Swatch(u32),
    /// A link of the About box (0 = repository, 1 = e-mail).
    Link(usize),
    By(By),
    Ok,
    /// Close without saving (unsaved-changes question).
    No,
    Cancel,
    Panel,
}

/// What a click or a key did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Outcome {
    None,
    Cancel,
    Ok,
    No,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Title,
    Section,
    Note,
    Label,
    /// A key of a shortcut, drawn as a keycap.
    Key,
    /// What a shortcut does.
    Body,
    /// The app's name, big and centred (About).
    Hero,
    /// Muted text, centred (About).
    Center,
}

/// A text of the dialog and where it goes.
struct Label {
    text: String,
    rect: D2D_RECT_F,
    style: Style,
}

#[derive(Default)]
pub(crate) struct Rects {
    pub panel: D2D_RECT_F,
    pub hits: Vec<(Hit, D2D_RECT_F)>,
    labels: Vec<Label>,
    /// Where the app's icon goes (About).
    icon: Option<D2D_RECT_F>,
}

pub(crate) struct Dialog {
    pub form: Form,
    /// The text box being typed into, and its text.
    pub typing: Option<Input>,
    pub input: Editor,
    pub rects: Rects,
}

impl Dialog {
    pub(crate) fn new(form: Form) -> Self {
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
    pub(crate) fn commit(&mut self) {
        let Some(i) = self.typing.take() else { return };
        let text = self.input.text.trim().to_owned();
        self.input.end();
        match (&mut self.form, i) {
            (Form::Save(f), Input::Name) => {
                if Some(text.as_str()) != f.suggestion() {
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
    pub(crate) fn click(&mut self, g: &Gfx, h: Hit, x: f32) -> Outcome {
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
            (_, Hit::No) => return Outcome::No,
            (Form::Save(f), Hit::What(w)) => {
                f.what = w;
                if !f.name_edited
                    && let Some(n) = f.suggestion()
                {
                    f.name = n.to_owned();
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
            (Form::Color(f), Hit::Swatch(c)) => f.color = c,
            (Form::About, Hit::Link(k)) => {
                let url = if k == 0 { REPO_URL.to_owned() } else { format!("mailto:{EMAIL}") };
                crate::platform::launch::open_url(&url);
            }
            (Form::Range(f), Hit::What(w)) => f.what = w,
            (Form::Range(f), Hit::AllVariations(all)) => f.variations = Some(all),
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
    pub(crate) fn key(&mut self, g: &Gfx, key: VIRTUAL_KEY, ctrl: bool, shift: bool) -> Outcome {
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

    pub(crate) fn on_char(&mut self, c: char) {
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

    pub(crate) fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        let inside = |b: &D2D_RECT_F| x >= b.left && x < b.right && y >= b.top && y < b.bottom;
        if !inside(&self.rects.panel) {
            return None;
        }
        Some(self.rects.hits.iter().find(|(_, b)| inside(b)).map_or(Hit::Panel, |(h, _)| *h))
    }
}

/// A game time typed as `m:ss` (or whole minutes), in seconds.
pub(crate) fn parse_time(text: &str) -> Option<u32> {
    let text = text.trim();
    match text.split_once(':') {
        Some((m, s)) => {
            let (m, s) = (m.trim().parse::<u32>().ok()?, s.trim().parse::<u32>().ok()?);
            (s < 60).then_some(m * 60 + s)
        }
        None => text.parse::<u32>().ok().map(|m| m * 60),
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
        let f = RangeForm {
            print: false,
            players: Vec::new(),
            what: What::Both,
            variations: None,
            by: By::Time,
            time: 35,
            steps: 3,
            frames: vec![frames],
        };
        assert_eq!(f.steps_at(35), vec![(0, 3)]);
        assert_eq!(f.time_of(3), Some(720));
    }
}
