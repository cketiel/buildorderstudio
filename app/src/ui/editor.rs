//! The build order editor: a panel at the right of the viewer, shown for
//! `.bo` documents.
//!
//! From top to bottom it holds where the build order comes from, its own
//! fields (title, matchup, tags, notes), the selected step (time, supply and
//! note, with any warning) and a palette of the race's items: clicking one
//! adds it as a step after the selected one.
//!
//! A replay is not edited: for a replay tab the panel says why, and points
//! to the header's "Save as build order..." button.
//!
//! Text is typed into one field at a time, drawn here and fed by `WM_CHAR`:
//! Enter or leaving the field keeps the change, Escape drops it.

use replay::build_order::Item;
use replay::data::{self, Kind};
use replay::header::Race;
use replay::tech::Availability;
use windows::Win32::Foundation::{HANDLE, HGLOBAL};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

use crate::platform::gfx::{Gfx, Painter, rect, rgba};
use crate::strings as s;
use crate::ui::theme::*;
use buildorder::bo::{self, BoFile};

/// Width of the panel, in logical pixels.
pub const PANEL_W: f32 = 320.0;
/// Height of a field row.
const ROW_H: f32 = 30.0;
const PAD: f32 = 14.0;
/// Width of the field labels.
const LABEL_W: f32 = 74.0;
/// Size of a palette cell: units and buildings, and research (more, and
/// wider pictures).
const CELL: f32 = 48.0;
const CELL_RESEARCH: f32 = 40.0;
/// Height of the warnings under the step card (two lines).
const WARN_H: f32 = 36.0;
/// The selected step's card: its height, the big icon and the labels of its fields.
const CARD_H: f32 = 34.0 + 4.0 * (ROW_H + 4.0) + 14.0;
const CARD_ICON: f32 = 92.0;
const CARD_LABEL_W: f32 = 66.0;
/// Height of the selected step's part (card, warnings, buttons).
const STEP_H: f32 = CARD_H + 8.0 + WARN_H + 40.0;
/// Width of the panel's scroll bar.
const SCROLL_W: f32 = 8.0;
/// Height of the box that explains the palette item pointed at.
const STATUS_H: f32 = 104.0;
/// Height of a suggested id under a field.
const SUGGEST_H: f32 = 24.0;
/// Most ids suggested at once.
pub const MAX_SUGGESTIONS: usize = 8;
/// Units that are not ordered on their own.
const NOT_ORDERED: [u16; 1] = [14];

/// A text field of the panel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Title,
    Matchup,
    Tags,
    Notes,
    Time,
    /// The step's frame: the exact value behind the time.
    Frame,
    Supply,
    Note,
    /// The frames and seconds calculator (nothing of the file).
    Calc,
    /// A key of the database format, kept as written in the file
    /// (several values are shown separated by commas).
    Key(&'static str),
}

/// Keys of the database format shown as fields, in order. The credits
/// (`contributor`) are shown read-only at the end of the Properties tab.
pub const DB_KEYS: [&str; 13] = [
    "id",
    "type",
    "difficulty",
    "era",
    "alias",
    "counters",
    "counters-soft",
    "main-vs",
    "map-strong",
    "map-weak",
    "checkpoint",
    "scout",
    "reference",
];

/// What separates several values of a key in its field: a semicolon for
/// keys whose values are sentences (they hold commas), a comma otherwise.
pub fn key_separator(key: &str) -> char {
    if matches!(key, "checkpoint" | "scout" | "reference" | "contributor") { ';' } else { ',' }
}

/// Values a key accepts, when it has a fixed list.
pub fn key_choices(key: &str) -> Option<&'static [&'static str]> {
    match key {
        "type" => Some(&["cheese", "aggressive", "all-in", "balanced", "economic", "defensive"]),
        "difficulty" => Some(&["beginner", "intermediate", "advanced"]),
        "era" => Some(&["classic", "modern", "both"]),
        _ => None,
    }
}

/// How a fixed value is shown: in capitals, in the interface's language.
pub fn choice_label(value: &str) -> String {
    let t = s::tr();
    let text = match value {
        "cheese" => t.type_cheese,
        "aggressive" => t.type_aggressive,
        "all-in" => t.type_all_in,
        "balanced" => t.type_balanced,
        "economic" => t.type_economic,
        "defensive" => t.type_defensive,
        "beginner" => t.difficulty_beginner,
        "intermediate" => t.difficulty_intermediate,
        "advanced" => t.difficulty_advanced,
        "classic" => t.era_classic,
        "modern" => t.era_modern,
        "both" => t.era_both,
        "" => "—",
        other => other,
    };
    text.to_uppercase()
}

/// Keys that take one value; the others take a list.
pub fn key_single(key: &str) -> bool {
    matches!(key, "id" | "type" | "difficulty" | "era")
}

/// `3:30 | text`, as `checkpoint` and `scout` are written.
fn is_timed(v: &str) -> bool {
    let Some((time, text)) = v.split_once(" | ") else { return false };
    let Some((m, s)) = time.split_once(':') else { return false };
    !m.is_empty()
        && m.bytes().all(|c| c.is_ascii_digit())
        && s.len() == 2
        && s.bytes().all(|c| c.is_ascii_digit())
        && s < "60"
        && !text.trim().is_empty()
}

/// `name | what | YYYY-MM-DD`, with an optional `| https://…`.
fn is_credit(v: &str) -> bool {
    let parts: Vec<&str> = v.split(" | ").collect();
    let date = |d: &str| d.len() == 10 && d.bytes().enumerate().all(|(i, c)| if i == 4 || i == 7 { c == b'-' } else { c.is_ascii_digit() });
    matches!(parts.len(), 3 | 4)
        && !parts[0].trim().is_empty()
        && !parts[1].trim().is_empty()
        && date(parts[2])
        && parts.get(3).is_none_or(|l| l.starts_with("https://"))
}

/// Checks a typed value with the rules of the database's `check.py`. `None` = valid.
pub fn key_problem(key: &str, text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if let Some(choices) = key_choices(key) {
        return (!choices.contains(&text)).then(|| choices.join(", "));
    }
    let is_id = |v: &str| {
        let b = v.as_bytes();
        b.len() > 4
            && b[0].is_ascii_lowercase()
            && b[1] == b'v'
            && b[2].is_ascii_lowercase()
            && b[3] == b'-'
            && v[4..].split('-').all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
    };
    match key {
        "id" | "counters" | "counters-soft" | "main-vs" => {
            text.split(',').map(str::trim).find(|v| !is_id(v)).map(|v| format!("{v}: zvt-2-hatch-muta"))
        }
        "checkpoint" | "scout" => {
            text.split(';').map(str::trim).filter(|v| !v.is_empty()).find(|v| !is_timed(v)).map(|v| format!("{v}: 3:30 | …"))
        }
        "reference" => text
            .split(';')
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .find(|v| !(v.starts_with("https://") && v.contains(" | ")))
            .map(|v| format!("{v}: https://… | …")),
        "contributor" => text
            .split(';')
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .find(|v| !is_credit(v))
            .map(|v| format!("{v}: name | what | YYYY-MM-DD")),
        _ => None,
    }
}

/// Groups of the palette.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Units,
    Buildings,
    Research,
}

impl Group {
    const ALL: [Group; 3] = [Group::Units, Group::Buildings, Group::Research];

    fn label(self) -> &'static str {
        let t = s::tr();
        match self {
            Group::Units => t.group_units,
            Group::Buildings => t.group_buildings,
            Group::Research => t.group_research,
        }
    }
}

/// What is under the pointer in the panel.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Field(Field),
    Group(Group),
    /// An item of the palette.
    Item(Item),
    Delete,
    Duplicate,
    /// A player of the file, to edit their steps (0 = own, 1 = opponent).
    Side(usize),
    /// A player's colour swatch: opens the colour choice.
    PlayerColor(usize),
    /// Add the opponent to a one-player build order.
    AddOpponent,
    /// A suggested id under the field being edited.
    Suggest(usize),
    /// The panel's tabs.
    Tab(Tab),
    /// The panel's scroll bar.
    Scrollbar,
    /// Opens the help page in an editor.
    EditHelp,
    /// Anywhere else in the panel.
    Panel,
}

/// Tabs of the panel. Steps comes first and is open by default: it is where
/// a build order is written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Steps,
    Properties,
    Help,
}

impl Tab {
    const ALL: [Tab; 3] = [Tab::Steps, Tab::Properties, Tab::Help];

    fn label(self) -> &'static str {
        let t = s::tr();
        match self {
            Tab::Steps => t.editor_tab_steps,
            Tab::Properties => t.editor_tab_properties,
            Tab::Help => t.editor_tab_help,
        }
    }
}

/// What a key did to the field being edited.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyResult {
    /// The key was used.
    Handled,
    /// Keep the value (Enter).
    Commit,
    /// Keep the value and go to the next field (Tab).
    Next,
    /// Drop the change (Escape).
    Cancel,
    /// Not a key of the field.
    Ignored,
}

/// State of the panel.
pub struct Editor {
    pub group: Group,
    /// Field being edited, if any.
    pub focus: Option<Field>,
    /// Text of that field.
    pub text: String,
    /// Caret and the other end of the selection, as byte offsets.
    pub caret: usize,
    pub anchor: usize,
    /// The text cannot be kept as it is (a time that does not read).
    pub invalid: bool,
    /// Scroll offset of the panel.
    pub scroll: f32,
    /// Build orders of the loaded databases, to suggest ids from.
    pub candidates: Vec<buildorder::suggest::Candidate>,
    /// Ids suggested for what is being typed: id and title.
    pub suggestions: Vec<(String, String)>,
    /// The suggestion Enter or Tab would take.
    pub pick: usize,
    /// What beats the build order, worked out from the other build orders'
    /// `counters` (never written in its own file).
    pub weak_vs: String,
    /// The copy of the database the open file is in, when it is not one of
    /// the loaded databases.
    pub db_copy: Option<buildorder::database::Database>,
    /// The tab shown.
    pub tab: Tab,
    /// The help, wrapped to the panel's width: text and kind (see [`HelpLine`]).
    pub help_lines: Vec<(String, HelpLine)>,
    /// Where the help comes from, shown above it.
    pub help_source: String,
    /// What was typed in the frames and seconds calculator.
    pub calc: String,
}

/// How a line of the help preview is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HelpLine {
    Heading,
    Text,
    /// An empty line between paragraphs.
    Gap,
}

/// Height of a line of the help preview.
pub fn help_line_h(kind: HelpLine) -> f32 {
    match kind {
        HelpLine::Heading => 26.0,
        HelpLine::Text => 18.0,
        HelpLine::Gap => 8.0,
    }
}

/// Markdown as the preview shows it: headings, paragraphs and list items,
/// with the emphasis marks taken out. Wrapping is left to the caller.
pub fn help_blocks(md: &str) -> Vec<(String, HelpLine)> {
    let clean = |s: &str| s.replace("**", "").replace('`', "").replace("\\[", "[");
    let mut out = Vec::new();
    for line in md.lines() {
        let l = line.trim();
        if l.is_empty() {
            if out.last().is_some_and(|(_, k)| *k != HelpLine::Gap) {
                out.push((String::new(), HelpLine::Gap));
            }
        } else if l.starts_with('#') {
            out.push((clean(l.trim_start_matches('#').trim()), HelpLine::Heading));
        } else if let Some(item) = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
            out.push((format!("• {}", clean(item)), HelpLine::Text));
        } else {
            out.push((clean(l), HelpLine::Text));
        }
    }
    out
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            group: Group::Units,
            focus: None,
            text: String::new(),
            caret: 0,
            anchor: 0,
            invalid: false,
            scroll: 0.0,
            candidates: Vec::new(),
            suggestions: Vec::new(),
            pick: 0,
            weak_vs: String::new(),
            db_copy: None,
            tab: Tab::Steps,
            help_lines: Vec::new(),
            help_source: String::new(),
            calc: String::new(),
        }
    }
}

/// Positions of the panel's parts, from [`layout`].
#[derive(Default)]
pub struct Rects {
    pub panel: D2D_RECT_F,
    pub hits: Vec<(Hit, D2D_RECT_F)>,
    /// Section headings: text and the top of the section.
    headings: Vec<(String, f32)>,
    /// Read-only rows: label, value, top.
    rows: Vec<(&'static str, String, f32)>,
    /// The selected step's card: its icon, name, kind and rectangle.
    step_card: Option<(Item, String, String, D2D_RECT_F)>,
    /// Credits: label, names (one a line) and top.
    credits: Vec<(&'static str, Vec<String>, f32)>,
    /// Scroll bar thumb, when the content is taller than the panel.
    pub thumb: Option<D2D_RECT_F>,
    /// A hint under a section: text and its rectangle.
    hints: Vec<(&'static str, D2D_RECT_F)>,
    /// Whether the edited player's steps follow the game's rules.
    rules: Option<(String, u32, D2D_RECT_F)>,
    /// Where the build order comes from: text, colour and rectangle.
    banner: Option<(String, u32, D2D_RECT_F)>,
    /// Warnings about the selected step: text, colour and rectangle.
    warnings: Vec<(String, u32, D2D_RECT_F)>,
    /// Height of everything, to clamp the scroll.
    pub content_h: f32,
    /// Whether each palette item can be ordered, the moment that is for,
    /// the players and the colour the icons take.
    ctx: PaletteContext,
    /// Box under the palette that explains the item pointed at.
    status: Option<D2D_RECT_F>,
    /// Where the calculator's answer goes.
    calc: Option<D2D_RECT_F>,
    /// The help preview: its lines, and where it comes from.
    help: Vec<(String, HelpLine, D2D_RECT_F)>,
    help_source: Option<(String, f32)>,
}

/// What the palette shows besides its items (see `App::palette_context`).
#[derive(Default, Clone)]
pub struct PaletteContext {
    /// Frame a step added now would get.
    pub at: u32,
    pub avail: Vec<(Item, Availability)>,
    /// Players the viewer shows: name, race, colour, and whether it is a
    /// reference line (from the database, not edited here).
    pub players: Vec<(String, Race, u32, bool)>,
    /// The player being edited.
    pub side: usize,
    /// Steps of the edited player that break the game's rules (item and
    /// time); `None` for a line that is not edited here.
    pub rules: Option<Vec<String>>,
    /// Colour of the player being edited.
    pub tint: u32,
    /// Worker of the player being edited (the scouting step's icon).
    pub worker: u16,
}

/// Items of a race in a group of the palette, in the order of the tables.
pub fn palette(race: Race, group: Group) -> Vec<Item> {
    match group {
        // The last cell is the worker sent to scout, a step of its own.
        Group::Units => data::UNITS
            .iter()
            .filter(|d| d.race == race && d.kind == Kind::Unit && !NOT_ORDERED.contains(&d.id))
            .map(|d| Item::Unit(d.id))
            .chain(std::iter::once(Item::Scout))
            .collect(),
        Group::Buildings => {
            data::UNITS.iter().filter(|d| d.race == race && d.kind == Kind::Building).map(|d| Item::Building(d.id)).collect()
        }
        Group::Research => data::TECHS
            .iter()
            .filter(|d| d.race == race)
            .map(|d| Item::Tech(d.id))
            .chain(data::UPGRADES.iter().filter(|d| d.race == race).map(|d| Item::Upgrade(d.id)))
            .collect(),
    }
}

/// Text a field shows when it is not being edited: the file's own fields
/// from `f`, the step's from `side` (the player being edited).
pub fn value(f: &BoFile, side: &BoFile, step: Option<usize>, field: Field) -> String {
    let st = step.and_then(|i| side.steps.get(i));
    match field {
        Field::Title => f.title.clone(),
        Field::Matchup => f.matchup.clone(),
        Field::Tags => f.tags.clone(),
        Field::Notes => f.notes.replace('\n', " "),
        Field::Time => st.map_or(String::new(), |s| bo::clock(s.frame)),
        Field::Frame => st.map_or(String::new(), |s| s.frame.to_string()),
        Field::Supply => st.map_or(String::new(), |s| bo::supply_text(s.supply_x2, s.cap_x2)),
        Field::Note => st.map_or(String::new(), |s| s.note.clone()),
        Field::Calc => String::new(),
        Field::Key(k) => f.values(k).collect::<Vec<_>>().join(&format!("{} ", key_separator(k))),
    }
}

/// Height a banner text needs in the panel's width (about 40 characters a
/// line, plus the padding).
fn banner_h(text: &str) -> f32 {
    let lines: usize = text.split('\n').map(|l| l.chars().count().div_ceil(40).max(1)).sum();
    lines as f32 * 17.0 + 14.0
}

/// Lays out the panel of a replay tab: why it is not edited, and the button
/// that saves a player's build order as `.bo`.
pub fn layout_replay(panel: D2D_RECT_F) -> Rects {
    let t = s::tr();
    let mut r = Rects { panel, ..Default::default() };
    let (x0, x1) = (panel.left + PAD, panel.right - PAD);
    let mut y = panel.top + 12.0;
    r.headings.push((t.editor_replay.to_owned(), y));
    y += 26.0;
    let h = banner_h(t.editor_replay_text) + 20.0;
    r.banner = Some((t.editor_replay_text.to_owned(), ACCENT, rect(x0, y, x1, y + h)));
    r.content_h = y + h + 10.0 - panel.top;
    r
}

/// The players: one row each (colour swatch, name, race), and the button to
/// add an opponent when there is only one.
fn layout_players(r: &mut Rects, ctx: &PaletteContext, mut y: f32) -> f32 {
    let t = s::tr();
    let (x0, x1) = (r.panel.left + PAD, r.panel.right - PAD);
    r.headings.push((t.editor_players.to_owned(), y));
    y += 26.0;
    for i in 0..ctx.players.len() {
        // The swatch first: a hit of its own over the row.
        r.hits.push((Hit::PlayerColor(i), rect(x0 + 6.0, y + 4.0, x0 + 30.0, y + 32.0)));
        r.hits.push((Hit::Side(i), rect(x0, y, x1, y + 36.0)));
        y += 42.0;
    }
    if ctx.players.len() < 2 {
        r.hits.push((Hit::AddOpponent, rect(x0, y, x1, y + 30.0)));
        y += 38.0;
    } else {
        r.hints.push((t.editor_players_hint, rect(x0, y - 4.0, x1, y + 16.0)));
        y += 20.0;
    }
    // Whether the build order follows the game's rules: told, never enforced.
    if let Some(breaks) = &ctx.rules {
        let (text, color) = if breaks.is_empty() {
            (format!("\u{2713}  {}", t.rules_ok), SUCCESS)
        } else {
            let list: Vec<String> = breaks.iter().take(6).cloned().collect();
            let more = if breaks.len() > 6 { ", …" } else { "" };
            (format!("\u{26A0}  {}", crate::i18n::fill(t.rules_bad, &[&breaks.len(), &format!("{}{more}", list.join(", "))])), WARNING)
        };
        let lines = (text.chars().count() as f32 * 6.4 / (x1 - x0 - 20.0)).ceil().max(1.0);
        let h = lines * 16.0 + 10.0;
        r.rules = Some((text, color, rect(x0, y + 4.0, x1, y + 4.0 + h)));
        y += h + 10.0;
    }
    y
}

/// Lays out the panel for a line shown for reference (from the database by
/// its id): the players, and why it is not edited here.
pub fn layout_locked(panel: D2D_RECT_F, id: &str, ctx: &PaletteContext) -> Rects {
    let t = s::tr();
    let mut r = Rects { panel, ctx: ctx.clone(), ..Default::default() };
    let (x0, x1) = (panel.left + PAD, panel.right - PAD);
    let mut y = layout_players(&mut r, ctx, panel.top + 12.0) + 10.0;
    r.headings.push((t.ref_locked.to_owned(), y));
    y += 26.0;
    let text = crate::i18n::fill(t.ref_locked_text, &[&id]);
    let h = banner_h(&text) + 20.0;
    r.banner = Some((text, ACCENT, rect(x0, y, x1, y + h)));
    r.content_h = y + h + 10.0 - panel.top;
    r
}

/// Lays out the panel in `panel` for a build order, with a step selected or
/// not. `warnings` are the selected step's, with their colours.
pub fn layout(
    panel: D2D_RECT_F,
    f: &BoFile,
    sf: &BoFile,
    step: Option<usize>,
    ed: &Editor,
    warnings: &[(String, u32)],
    ctx: &PaletteContext,
) -> Rects {
    let mut r = Rects { panel, ctx: ctx.clone(), ..Default::default() };
    let top = panel.top + 12.0 - ed.scroll;
    let (x0, x1) = (panel.left + PAD, panel.right - PAD);
    let third = (x1 - x0) / 3.0;
    for (k, tab) in Tab::ALL.into_iter().enumerate() {
        let left = x0 + k as f32 * third;
        r.hits.push((Hit::Tab(tab), rect(left, top, left + third, top + 26.0)));
    }
    let y = top + 36.0;
    let end = match ed.tab {
        Tab::Help => layout_help(&mut r, ed, y),
        Tab::Properties => layout_properties(&mut r, f, ed, y),
        Tab::Steps => layout_steps(&mut r, sf, step, warnings, ctx, ed.group, y),
    };
    r.content_h = end + ed.scroll - panel.top;
    let view = panel.bottom - panel.top;
    if r.content_h > view + 0.5 {
        let size = (view * view / r.content_h).max(28.0);
        let at = panel.top + (view - size) * ed.scroll / (r.content_h - view);
        let thumb = rect(panel.right - SCROLL_W - 2.0, at, panel.right - 2.0, at + size);
        r.thumb = Some(thumb);
        r.hits.insert(0, (Hit::Scrollbar, rect(panel.right - SCROLL_W - 4.0, panel.top, panel.right, panel.bottom)));
    }
    r
}

fn field_row(r: &mut Rects, y: &mut f32, field: Field) {
    let (x0, x1) = (r.panel.left + PAD, r.panel.right - PAD);
    r.hits.push((Hit::Field(field), rect(x0 + LABEL_W, *y, x1, *y + ROW_H - 4.0)));
    *y += ROW_H + 4.0;
}

fn layout_help(r: &mut Rects, ed: &Editor, mut y: f32) -> f32 {
    let t = s::tr();
    let (x0, x1) = (r.panel.left + PAD, r.panel.right - PAD);
    r.hints.push((t.help_preview_hint, rect(x0, y, x1, y + 34.0)));
    y += 38.0;
    r.hits.push((Hit::EditHelp, rect(x0, y, x1, y + 30.0)));
    y += 40.0;
    r.help_source = Some((ed.help_source.clone(), y));
    y += 22.0;
    for (text, kind) in &ed.help_lines {
        let h = help_line_h(*kind);
        r.help.push((text.clone(), *kind, rect(x0, y, x1, y + h)));
        y += h;
    }
    y + 20.0
}

/// The Properties tab: where the build order comes from, its fields, the
/// database's keys, what beats it and who wrote it.
fn layout_properties(r: &mut Rects, f: &BoFile, ed: &Editor, mut y: f32) -> f32 {
    let t = s::tr();
    let (x0, x1) = (r.panel.left + PAD, r.panel.right - PAD);
    r.headings.push((t.editor_build_order.to_owned(), y));
    y += 26.0;
    let (text, color) = match f.origin {
        bo::Origin::Replay => (t.origin_replay, ACCENT),
        bo::Origin::Edited => (t.origin_edited, WARNING),
        bo::Origin::Scratch => (t.origin_scratch, MUTED),
    };
    let h = banner_h(text);
    r.banner = Some((text.to_owned(), color, rect(x0, y, x1, y + h)));
    y += h + 10.0;
    for field in [Field::Title, Field::Matchup, Field::Tags, Field::Notes] {
        field_row(r, &mut y, field);
    }

    // The keys of the official database, for build orders meant for it.
    y += 10.0;
    r.headings.push((t.editor_database.to_owned(), y));
    y += 26.0;
    for k in DB_KEYS {
        field_row(r, &mut y, Field::Key(k));
        if ed.focus == Some(Field::Key(k)) {
            for i in 0..ed.suggestions.len() {
                r.hits.push((Hit::Suggest(i), rect(x0 + LABEL_W, y - 4.0, x1, y + SUGGEST_H - 5.0)));
                y += SUGGEST_H;
            }
        }
    }
    let weak = if ed.weak_vs.is_empty() { t.weak_unknown.to_owned() } else { ed.weak_vs.clone() };
    r.rows.push((t.key_weak_vs, weak, y));
    y += ROW_H + 4.0;

    // Who wrote it and who improved it.
    y += 10.0;
    r.headings.push((t.editor_credits.to_owned(), y));
    y += 26.0;
    let people = f.contributors();
    let line = |c: &bo::Contributor| if c.what.is_empty() { c.name.clone() } else { format!("{} · {}", c.name, c.what) };
    let author = people.first().map_or_else(|| vec!["—".to_owned()], |c| vec![line(c)]);
    let others: Vec<String> = people.iter().skip(1).map(line).collect();
    let others = if others.is_empty() { vec!["—".to_owned()] } else { others };
    for (label, names) in [(t.credits_author, author), (t.credits_contributors, others)] {
        let n = names.len() as f32;
        r.credits.push((label, names, y));
        y += n * 20.0 + 12.0;
    }
    y + 10.0
}

/// The Steps tab: whose steps are edited, the selected step and the palette.
fn layout_steps(
    r: &mut Rects,
    sf: &BoFile,
    step: Option<usize>,
    warnings: &[(String, u32)],
    ctx: &PaletteContext,
    group: Group,
    mut y: f32,
) -> f32 {
    let t = s::tr();
    let (x0, x1) = (r.panel.left + PAD, r.panel.right - PAD);
    y = layout_players(r, ctx, y);

    y += 10.0;
    match step.and_then(|i| sf.steps.get(i).map(|st| (i, st))) {
        Some((i, st)) => {
            r.headings.push((s::editor_step(i + 1, sf.steps.len()), y));
            y += 26.0;
            // The card: the big icon on the left, the name and the fields on the right.
            let card = rect(x0, y, x1, y + CARD_H);
            r.step_card = Some((st.item, s::item_label(st.item, st.level), item_kind(st.item).to_owned(), card));
            let fx0 = x0 + 10.0 + CARD_ICON + 12.0 + CARD_LABEL_W;
            let mut fy = y + 40.0;
            for field in [Field::Time, Field::Frame, Field::Supply, Field::Note] {
                r.hits.push((Hit::Field(field), rect(fx0, fy, x1 - 10.0, fy + ROW_H - 4.0)));
                fy += ROW_H + 4.0;
            }
            y += CARD_H + 8.0;
            // Each warning in full, as tall as its text needs.
            let mut wy = y;
            for (text, color) in warnings {
                let lines = (text.chars().count() as f32 * 6.4 / (x1 - x0 - 20.0)).ceil().max(1.0);
                let h = lines * 16.0 + 12.0;
                r.warnings.push((text.clone(), *color, rect(x0, wy, x1, wy + h)));
                wy += h + 6.0;
            }
            y = wy.max(y + WARN_H);
            let half = (x1 - x0 - 8.0) / 2.0;
            r.hits.push((Hit::Delete, rect(x0, y + 2.0, x0 + half, y + 30.0)));
            r.hits.push((Hit::Duplicate, rect(x0 + half + 8.0, y + 2.0, x1, y + 30.0)));
            y += 40.0;
        }
        None => {
            r.headings.push((t.editor_step_none.to_owned(), y));
            y += 26.0;
            r.hints.push((t.editor_step_hint, rect(x0, y, x1, y + 40.0)));
            // As tall as a selected step, so the palette below never moves.
            y += STEP_H;
        }
    }

    y += 10.0;
    r.headings.push((t.editor_add.to_owned(), y));
    y += 26.0;
    let tab_w = (x1 - x0) / 3.0;
    for (k, g) in Group::ALL.into_iter().enumerate() {
        let left = x0 + k as f32 * tab_w;
        r.hits.push((Hit::Group(g), rect(left, y, left + tab_w, y + 26.0)));
    }
    y += 34.0;
    // The cells, centred in the panel's width.
    let cell = if group == Group::Research { CELL_RESEARCH } else { CELL };
    let per_row = ((x1 - x0 + 4.0) / cell).floor().max(1.0) as usize;
    let left = x0 + ((x1 - x0) - (per_row as f32 * cell - 4.0)) / 2.0;
    let items: Vec<Item> = ctx.avail.iter().map(|(i, _)| *i).collect();
    for (k, item) in items.iter().enumerate() {
        let (cx, cy) = (left + (k % per_row) as f32 * cell, y + (k / per_row) as f32 * cell);
        r.hits.push((Hit::Item(*item), rect(cx, cy, cx + cell - 4.0, cy + cell - 4.0)));
    }
    y += items.len().div_ceil(per_row) as f32 * cell + 6.0;
    // What the item pointed at needs, always in the same place.
    r.status = Some(rect(x0, y, x1, y + STATUS_H));
    y += STATUS_H + 8.0;
    r.hints.push((t.avail_legend, rect(x0, y, x1, y + 34.0)));
    y += 48.0;
    // Frames and seconds: every rule counts frames, the clock shows seconds.
    r.headings.push((t.calc_title.to_owned(), y));
    y += 26.0;
    r.hits.push((Hit::Field(Field::Calc), rect(x0, y, x1, y + ROW_H - 4.0)));
    y += ROW_H;
    r.calc = Some(rect(x0, y, x1, y + 40.0));
    y + 48.0
}

/// The calculator's answer for what was typed: frames ("200"), seconds
/// ("8.4s", "8,4 s") or a clock ("1:30"); both ways, at 42 ms a frame.
pub fn calc_answer(text: &str) -> Option<String> {
    let t = s::tr();
    let text = text.trim().to_lowercase().replace(',', ".");
    if text.is_empty() {
        return Some(t.calc_rate.to_owned());
    }
    let secs: f64 = if let Some(v) = text.strip_suffix('s') {
        v.trim().parse().ok()?
    } else if let Some((m, sec)) = text.split_once(':') {
        m.trim().parse::<f64>().ok()? * 60.0 + sec.trim().parse::<f64>().ok()?
    } else {
        let frames: u32 = text.parse().ok()?;
        return Some(crate::i18n::fill(t.calc_frames, &[&frames, &crate::document::editing::secs(frames), &bo::clock(frames)]));
    };
    let frames = (secs / 0.042).round() as u32;
    let shown = format!("{secs:.1} s");
    let shown = if crate::i18n::active().locale().starts_with("es") { shown.replace('.', ",") } else { shown };
    Some(crate::i18n::fill(t.calc_secs, &[&shown, &bo::clock(frames), &frames]))
}

/// What kind of thing an item is, for the step card.
fn item_kind(item: Item) -> &'static str {
    let t = s::tr();
    match item {
        Item::Unit(_) => t.kind_unit,
        Item::Building(_) => t.kind_building,
        Item::Tech(_) => t.kind_tech,
        Item::Scout => t.kind_scout,
        _ => t.kind_upgrade,
    }
}

/// What is under the pointer.
pub fn hit(r: &Rects, x: f32, y: f32) -> Option<Hit> {
    let p = r.panel;
    if !(x >= p.left && x < p.right && y >= p.top && y < p.bottom) {
        return None;
    }
    let found = r.hits.iter().find(|(_, b)| x >= b.left && x < b.right && y >= b.top && y < b.bottom).map(|(h, _)| *h);
    Some(found.unwrap_or(Hit::Panel))
}

/// Rectangle of a field, if it is laid out.
pub fn field_rect(r: &Rects, field: Field) -> Option<D2D_RECT_F> {
    r.hits.iter().find(|(h, _)| *h == Hit::Field(field)).map(|(_, b)| *b)
}

/// Label of a field.
fn label(field: Field) -> &'static str {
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
fn placeholder(field: Field) -> Option<&'static str> {
    let t = s::tr();
    Some(match field {
        Field::Tags => t.hint_tags,
        Field::Notes => t.hint_notes,
        Field::Key("alias") => t.hint_alias,
        Field::Key("counters") | Field::Key("counters-soft") | Field::Key("main-vs") => t.hint_counters,
        Field::Key("map-strong") | Field::Key("map-weak") => t.hint_maps,
        Field::Key("checkpoint") => t.hint_checkpoint,
        Field::Key("scout") => t.hint_scout,
        Field::Key("reference") => t.hint_reference,
        Field::Calc => t.calc_hint,
        _ => return None,
    })
}

/// Draws the panel.
#[allow(clippy::too_many_arguments)]
pub fn paint(
    p: &Painter,
    g: &Gfx,
    r: &Rects,
    side: Option<&BoFile>,
    f: Option<&BoFile>,
    step: Option<usize>,
    ed: &Editor,
    hover: Option<Hit>,
) {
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
    if let Some((item, name, kind, c)) = &r.step_card {
        paint_card(p, g, *item, name, kind, *c, (r.ctx.tint, r.ctx.worker));
    }
    for (label, names, y) in &r.credits {
        p.text(label, &fonts.small, rect(x0, *y + 2.0, x0 + LABEL_W, *y + 20.0), rgba(MUTED, 1.0));
        for (k, name) in names.iter().enumerate() {
            let ny = *y + k as f32 * 20.0;
            p.text(name, &fonts.body, rect(x0 + LABEL_W + 8.0, ny, x1, ny + 20.0), rgba(TEXT, 1.0));
        }
    }
    for (lab, val, y) in &r.rows {
        p.text(lab, &fonts.small, rect(x0, *y + 4.0, x0 + LABEL_W, *y + ROW_H - 4.0), rgba(MUTED, 1.0));
        p.text(val, &fonts.body, rect(x0 + LABEL_W + 8.0, *y + 2.0, x1, *y + ROW_H - 4.0), rgba(TEXT, 1.0));
    }
    for (text, b) in &r.hints {
        crate::ui::shell::paint_wrapped(p, g, text, *b);
    }
    if let Some((text, color, b)) = &r.rules {
        let (color, b) = (*color, *b);
        p.fill_round(b, 4.0, rgba(color, 0.10));
        p.fill_round(rect(b.left, b.top, b.left + 3.0, b.bottom), 1.5, rgba(color, 0.9));
        crate::ui::shell::paint_wrapped_in(p, g, text, rect(b.left + 10.0, b.top + 5.0, b.right - 6.0, b.bottom), &fonts.small, TEXT);
    }
    if let Some((text, color, b)) = &r.banner {
        let (color, b) = (*color, *b);
        p.fill_round(b, 4.0, rgba(color, 0.10));
        p.fill_round(rect(b.left, b.top, b.left + 3.0, b.bottom), 1.5, rgba(color, 0.9));
        crate::ui::shell::paint_wrapped_in(p, g, text, rect(b.left + 10.0, b.top + 6.0, b.right - 6.0, b.bottom), &fonts.small, TEXT);
    }
    for (text, color, b) in &r.warnings {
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
                    paint_field(p, g, b, field, f, sf, step, ed, on);
                }
            }
            Hit::Side(i) => {
                let Some((name, race, color, reference)) = r.ctx.players.get(i) else { continue };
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
                let mid = (b.top + b.bottom) / 2.0;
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
            Hit::PlayerColor(_) => {}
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
                        if item == Item::Scout {
                            p.scout_icon(r.ctx.worker, icon_r, rgba(r.ctx.tint, 1.0), 1.0);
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
            Hit::Suggest(i) => {
                let Some((id, title)) = ed.suggestions.get(i) else { continue };
                let picked = i == ed.pick;
                p.fill(b, rgba(if on || picked { CARD_HOVER } else { CARD }, 1.0));
                if picked {
                    p.fill(rect(b.left, b.top, b.left + 2.0, b.bottom), rgba(ACCENT, 1.0));
                }
                let w = b.right - b.left;
                if matches!(ed.focus, Some(Field::Key(k)) if key_choices(k).is_some()) {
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
            Hit::Panel | Hit::Scrollbar => {}
        }
    }
    if let Some((text, y)) = &r.help_source {
        p.text(text, &fonts.small, rect(x0, *y, x1, *y + 18.0), rgba(MUTED, 1.0));
    }
    for (text, kind, b) in &r.help {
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
fn paint_card(p: &Painter, g: &Gfx, item: Item, name: &str, kind: &str, c: D2D_RECT_F, (tint, worker): (u32, u16)) {
    let fonts = &g.fonts;
    p.fill_round(c, 8.0, rgba(CARD, 1.0));
    p.stroke_round(rect(c.left + 0.5, c.top + 0.5, c.right - 0.5, c.bottom - 0.5), 8.0, rgba(tint, 0.55), 1.0);
    p.fill_round(rect(c.left, c.top + 10.0, c.left + 3.0, c.bottom - 10.0), 1.5, rgba(tint, 1.0));
    let mid = (c.top + c.bottom) / 2.0;
    let box_ = rect(c.left + 10.0, mid - CARD_ICON / 2.0, c.left + 10.0 + CARD_ICON, mid + CARD_ICON / 2.0);
    p.fill_round(box_, 8.0, rgba(BG, 0.85));
    p.fill_round(box_, 8.0, rgba(tint, 0.10));
    p.stroke_round(rect(box_.left + 0.5, box_.top + 0.5, box_.right - 0.5, box_.bottom - 0.5), 8.0, rgba(tint, 0.8), 1.0);
    let icon = rect(box_.left + 6.0, box_.top + 6.0, box_.right - 6.0, box_.bottom - 6.0);
    if item == Item::Scout {
        p.scout_icon(worker, icon, rgba(tint, 1.0), 1.0);
    } else {
        crate::ui::view::item_image(p, item, icon, tint, 1.0);
    }
    let rx = box_.right + 12.0;
    p.text(name, &fonts.bold, rect(rx, c.top + 8.0, c.right - 10.0, c.top + 28.0), rgba(TEXT, 1.0));
    p.text(kind, &fonts.small, rect(rx, c.top + 24.0, c.right - 10.0, c.top + 40.0), rgba(tint, 1.0));
}

/// A small icon in the bottom-right corner of a palette cell.
fn badge(p: &Painter, g: &Gfx, b: D2D_RECT_F, glyph: &str, color: u32) {
    let c = rect(b.right - 15.0, b.bottom - 15.0, b.right - 1.0, b.bottom - 1.0);
    p.fill_round(c, 7.0, rgba(BG, 0.9));
    crate::ui::view::centered(p, g, glyph, &g.fonts.icons, rect(c.left, c.top + 1.0, c.right, c.bottom), rgba(color, 1.0));
}

/// The box under the palette: what the item pointed at needs and how to
/// make it possible, in the manner of the game's own tooltips.
fn paint_status(p: &Painter, g: &Gfx, r: &Rects, b: D2D_RECT_F, hover: Option<Hit>) {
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
}

/// How long an item takes and the animation added at its end, if any.
fn time_line(item: Item) -> String {
    let t = s::tr();
    let base = match item {
        Item::Unit(id) | Item::Building(id) => replay::data::unit(id).map_or(0, |d| d.time as u32),
        _ => bo::build_time(item, 0),
    };
    let mut line = t.item_time.replace("{s}", &format!("{:.1}", base as f64 * 0.042)).replace("{f}", &base.to_string());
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

/// Draws a text field: its label, its box, and the text with the caret and
/// the selection when it is being edited.
#[allow(clippy::too_many_arguments)]
fn paint_field(
    p: &Painter,
    g: &Gfx,
    b: D2D_RECT_F,
    field: Field,
    f: &BoFile,
    side: &BoFile,
    step: Option<usize>,
    ed: &Editor,
    hovered: bool,
) {
    let fonts = &g.fonts;
    let lw = if matches!(field, Field::Time | Field::Frame | Field::Supply | Field::Note) { CARD_LABEL_W } else { LABEL_W };
    p.text(label(field), &fonts.small, rect(b.left - lw, b.top + 4.0, b.left - 6.0, b.bottom), rgba(MUTED, 1.0));
    let editing = ed.focus == Some(field);
    let choice = matches!(field, Field::Key(k) if key_choices(k).is_some());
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
                p.text(hint, &fonts.small, rect(inner.left, b.top + 1.0, inner.right + 4000.0, b.bottom), rgba(FAINT, 1.0))
            }
            _ => p.text(&v, &fonts.body, rect(inner.left, b.top + 1.0, inner.right + 4000.0, b.bottom), rgba(TEXT, 1.0)),
        }
    }
    p.unclip();
}

impl Editor {
    /// Starts editing a field with its current text, all of it selected.
    pub fn begin(&mut self, field: Field, text: String) {
        self.focus = Some(field);
        self.caret = text.len();
        self.anchor = 0;
        self.text = text;
        self.invalid = false;
    }

    /// Stops editing.
    pub fn end(&mut self) {
        self.focus = None;
        self.invalid = false;
        self.suggestions.clear();
    }

    /// Works out the suggestions for the field being edited: ids that match
    /// the part typed after the last comma. `own` is the build order's own id.
    pub fn update_suggestions(&mut self, own: &str) {
        self.suggestions.clear();
        self.pick = 0;
        let Some(Field::Key(k)) = self.focus else { return };
        if let Some(choices) = key_choices(k) {
            // Every value, with the empty one first to clear the field.
            self.suggestions = [""].iter().chain(choices).map(|v| (v.to_string(), String::new())).collect();
            self.pick = self.suggestions.iter().position(|(v, _)| *v == self.text.trim()).unwrap_or(0);
            return;
        }
        if !matches!(k, "id" | "counters" | "counters-soft" | "main-vs") {
            return;
        }
        let typed: Vec<&str> = self.text.split(',').map(str::trim).collect();
        let segment = buildorder::suggest::segment(&self.text);
        let mut exclude: Vec<&str> = typed[..typed.len().saturating_sub(1)].to_vec();
        if k != "id" {
            exclude.push(own);
        }
        self.suggestions = buildorder::suggest::rank(segment, &self.candidates, &exclude, MAX_SUGGESTIONS)
            .into_iter()
            .filter(|c| c.id != segment || k == "id")
            .map(|c| (c.id.clone(), c.title.clone()))
            .collect();
    }

    /// Takes a suggestion into the field, in place of the part being typed.
    pub fn accept_suggestion(&mut self, i: usize) -> bool {
        let Some((id, _)) = self.suggestions.get(i).cloned() else { return false };
        if matches!(self.focus, Some(Field::Key(k)) if key_choices(k).is_some()) {
            self.text = id;
            self.caret = self.text.len();
            self.anchor = self.caret;
            self.suggestions.clear();
            return true;
        }
        self.text = buildorder::suggest::accept(&self.text, &id);
        self.caret = self.text.len();
        self.anchor = self.caret;
        self.suggestions.clear();
        self.invalid = false;
        true
    }

    /// Places the caret at a pointer position `x` inside the field box `b`.
    pub fn click(&mut self, g: &Gfx, b: D2D_RECT_F, x: f32, extend: bool) {
        let inner_w = b.right - b.left - 16.0;
        let caret_x = g.measure(&self.text[..self.caret], &g.fonts.body);
        let shift = (caret_x - inner_w).max(0.0);
        let target = x - (b.left + 7.0) + shift;
        let mut best = (0, f32::MAX);
        for (i, _) in self.text.char_indices().chain([(self.text.len(), ' ')]) {
            let d = (g.measure(&self.text[..i], &g.fonts.body) - target).abs();
            if d < best.1 {
                best = (i, d);
            }
        }
        self.caret = best.0;
        if !extend {
            self.anchor = self.caret;
        }
    }

    /// Types a character, replacing the selection.
    pub fn on_char(&mut self, c: char) {
        if c.is_control() || matches!(self.focus, Some(Field::Key(k)) if key_choices(k).is_some()) {
            return;
        }
        self.delete_selection();
        self.text.insert(self.caret, c);
        self.caret += c.len_utf8();
        self.anchor = self.caret;
        self.invalid = false;
    }

    /// Handles a key while a field is being edited.
    pub fn on_key(&mut self, key: VIRTUAL_KEY, ctrl: bool, shift: bool) -> KeyResult {
        let prev = |s: &str, i: usize| s[..i].char_indices().next_back().map_or(0, |(k, _)| k);
        let next = |s: &str, i: usize| s[i..].chars().next().map_or(i, |c| i + c.len_utf8());
        match key {
            VK_RETURN => return KeyResult::Commit,
            VK_ESCAPE => return KeyResult::Cancel,
            VK_TAB => return KeyResult::Next,
            VK_LEFT | VK_RIGHT | VK_HOME | VK_END => {
                self.caret = match key {
                    VK_LEFT if !shift && self.caret != self.anchor => self.caret.min(self.anchor),
                    VK_RIGHT if !shift && self.caret != self.anchor => self.caret.max(self.anchor),
                    VK_LEFT => prev(&self.text, self.caret),
                    VK_RIGHT => next(&self.text, self.caret),
                    VK_HOME => 0,
                    _ => self.text.len(),
                };
                if !shift {
                    self.anchor = self.caret;
                }
            }
            VK_BACK | VK_DELETE => {
                if self.caret == self.anchor {
                    if key == VK_BACK {
                        self.anchor = prev(&self.text, self.caret);
                    } else {
                        self.anchor = next(&self.text, self.caret);
                    }
                }
                self.delete_selection();
                self.invalid = false;
            }
            _ if ctrl && key == VK_A => {
                self.anchor = 0;
                self.caret = self.text.len();
            }
            _ if ctrl && (key == VK_C || key == VK_X) => {
                let (a, c) = (self.anchor.min(self.caret), self.anchor.max(self.caret));
                if a != c {
                    set_clipboard(&self.text[a..c]);
                    if key == VK_X {
                        self.delete_selection();
                    }
                }
            }
            _ if ctrl && key == VK_V => {
                if let Some(text) = get_clipboard() {
                    self.delete_selection();
                    let line: String = text.chars().map(|c| if c == '\n' || c == '\r' || c == '\t' { ' ' } else { c }).collect();
                    self.text.insert_str(self.caret, &line);
                    self.caret += line.len();
                    self.anchor = self.caret;
                    self.invalid = false;
                }
            }
            // Other keys with Ctrl (Ctrl+S, Ctrl+Z…) go to the window.
            _ if ctrl => return KeyResult::Ignored,
            _ => return if (0x20..0x80).contains(&key.0) || key.0 >= 0xba { KeyResult::Handled } else { KeyResult::Ignored },
        }
        KeyResult::Handled
    }

    fn delete_selection(&mut self) {
        let (a, c) = (self.anchor.min(self.caret), self.anchor.max(self.caret));
        self.text.replace_range(a..c, "");
        self.caret = a;
        self.anchor = a;
    }
}

/// The field after another one, in the panel's order (Tab).
pub fn next_field(field: Field, has_step: bool) -> Option<Field> {
    let order = if matches!(field, Field::Time | Field::Frame | Field::Supply | Field::Note) {
        if !has_step {
            return None;
        }
        vec![Field::Time, Field::Frame, Field::Supply, Field::Note]
    } else {
        let mut order = vec![Field::Title, Field::Matchup, Field::Tags, Field::Notes];
        order.extend(DB_KEYS.map(Field::Key));
        order
    };
    let i = order.iter().position(|&f| f == field)?;
    order.get(i + 1).copied()
}

/// Text on the clipboard, if any.
pub fn get_clipboard() -> Option<String> {
    unsafe {
        OpenClipboard(None).ok()?;
        let text = (|| {
            let h = GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?;
            let hg = HGLOBAL(h.0);
            let p = GlobalLock(hg) as *const u16;
            if p.is_null() {
                return None;
            }
            let mut len = 0;
            while *p.add(len) != 0 {
                len += 1;
            }
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
            let _ = GlobalUnlock(hg);
            Some(s)
        })();
        let _ = CloseClipboard();
        text
    }
}

/// Puts text on the clipboard.
pub fn set_clipboard(text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        if let Ok(hg) = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2) {
            let p = GlobalLock(hg) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
                let _ = GlobalUnlock(hg);
                // The clipboard owns the memory from here on.
                let _ = SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(hg.0)));
            }
        }
        let _ = CloseClipboard();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_and_moving_the_caret() {
        let mut ed = Editor::default();
        ed.begin(Field::Title, "2 Gate".into());
        // Everything is selected: typing replaces it.
        ed.on_char('Z');
        assert_eq!(ed.text, "Z");
        ed.on_char('é');
        ed.on_key(VK_LEFT, false, false);
        ed.on_char('x');
        assert_eq!(ed.text, "Zxé");
        ed.on_key(VK_END, false, false);
        ed.on_key(VK_BACK, false, false);
        assert_eq!(ed.text, "Zx");
        ed.on_key(VK_HOME, false, true);
        ed.on_key(VK_DELETE, false, false);
        assert_eq!(ed.text, "");
        assert_eq!(ed.on_key(VK_RETURN, false, false), KeyResult::Commit);
        assert_eq!(ed.on_key(VK_S, true, false), KeyResult::Ignored);
    }

    #[test]
    fn palettes_hold_each_race_s_items() {
        let units = palette(Race::Protoss, Group::Units);
        assert!(units.contains(&Item::Unit(64)) && !units.contains(&Item::Unit(7)));
        assert!(!palette(Race::Terran, Group::Units).contains(&Item::Unit(14)));
        assert!(palette(Race::Zerg, Group::Buildings).contains(&Item::Building(142)));
        assert!(palette(Race::Terran, Group::Research).contains(&Item::Tech(0)));
        assert_eq!(next_field(Field::Notes, false), Some(Field::Key("id")));
        // Tab stays in its tab: the properties end at the last key, the step's fields at the note.
        assert_eq!(next_field(Field::Key("reference"), true), None);
        assert_eq!(next_field(Field::Time, true), Some(Field::Frame));
        assert_eq!(next_field(Field::Frame, true), Some(Field::Supply));
        assert_eq!(next_field(Field::Note, true), None);
    }

    #[test]
    fn key_rules() {
        assert!(key_problem("type", "all-in").is_none());
        assert!(key_problem("type", "fast").is_some());
        assert!(key_problem("counters", "zvt-2-hatch-muta, pvz-a").is_none());
        assert!(key_problem("counters", "muta").is_some());
        assert!(key_problem("checkpoint", "3:30 | 2 Gateway, Core; 4:10 | Expand").is_none());
        assert!(key_problem("checkpoint", "3:75 | x").is_some());
        assert!(key_problem("reference", "https://x.y | Flash vs Jaedong").is_none());
        assert!(key_problem("reference", "Flash vs Jaedong").is_some());
        assert!(key_problem("contributor", "Ana | timings | 2026-12-05; Bo | help | 2026-12-06 | https://b.c").is_none());
        assert!(key_problem("contributor", "Ana | timings").is_some());
    }

    #[test]
    fn help_markdown() {
        let b = help_blocks("# Title\n\nSome **bold** `x`.\n- one\n\n\n## Next\n");
        assert_eq!(b[0], ("Title".into(), HelpLine::Heading));
        assert_eq!(b[1].1, HelpLine::Gap);
        assert_eq!(b[2], ("Some bold x.".into(), HelpLine::Text));
        assert_eq!(b[3], ("• one".into(), HelpLine::Text));
        assert_eq!(b[4].1, HelpLine::Gap);
        assert_eq!(b[5], ("Next".into(), HelpLine::Heading));
    }
}
