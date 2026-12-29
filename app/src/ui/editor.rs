//! The build order editor: a panel at the right of the viewer, shown for
//! `.bo` documents.
//!
//! From top to bottom it holds where the build order comes from, its own
//! fields (title, matchup, tags, notes), the selected step (time, supply and
//! note, with any warning) and a palette of the race's items: clicking one
//! adds it as a step after the selected one.
//!
//! A replay is not edited: for a replay tab the panel says why, points to the
//! header's "Save as build order..." button and shows what the measured
//! travel times tell of its map.
//!
//! Text is typed into one field at a time, drawn here and fed by `WM_CHAR`:
//! Enter or leaving the field keeps the change, Escape drops it.
//!
//! | Module | Purpose |
//! | --- | --- |
//! | `field` | Editing the text of a field |
//! | `keys` | The database keys of the format |
//! | `layout` | Where everything of the panel goes |
//! | `map_section` | The map section of a replay's panel |
//! | `minimap` | The minimap of a replay's panel and of the Map tab |
//! | `paint` | Drawing the panel |
//! | `plan` | The Map tab: a build order on a chosen map |

mod facts;
pub(crate) use facts::speed as speed_text;
mod field;
mod keys;
mod layout;
mod map_section;
mod minimap;
mod paint;
mod plan;
pub(crate) use keys::{DB_KEYS, field_choices, key_problem, key_separator, key_single};
pub(crate) use layout::{help_blocks, layout, layout_locked, layout_replay};
pub(crate) use map_section::{lines as map_lines, map_title};
pub(crate) use minimap::{Minimap, Overview};
pub(crate) use paint::{Edited, paint};
pub(crate) use plan::{MapChoice, Plan, PlanView, layout_plan};

use replay::build_order::Item;
use replay::data::{self, Kind};
use replay::header::Race;
use replay::ids::UnitType;
use replay::tech::Availability;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

use crate::strings as s;
use crate::ui::view::PlayerLabel;
use buildorder::bo::{self, BoFile};

/// Width of the panel, in logical pixels.
pub(crate) const PANEL_W: f32 = 320.0;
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
const CARD_H: f32 = 34.0 + 5.0 * (ROW_H + 4.0) + 14.0;
const CARD_ICON: f32 = 92.0;
const CARD_LABEL_W: f32 = 66.0;
/// Height of the selected step's part (card, warnings, buttons).
const STEP_H: f32 = CARD_H + 8.0 + WARN_H + 40.0 + 28.0;
/// Width of the panel's scroll bar.
const SCROLL_W: f32 = 8.0;
/// Height of the box that explains the palette item pointed at.
const STATUS_H: f32 = 104.0;
/// Height of a row of [`facts`] in it.
const FACT_H: f32 = 17.0;
/// Height of a suggested id under a field.
const SUGGEST_H: f32 = 24.0;
/// Most ids suggested at once.
pub(crate) const MAX_SUGGESTIONS: usize = 8;
/// Units that are not ordered on their own.
const NOT_ORDERED: [UnitType; 1] = [UnitType::NUCLEAR_MISSILE];

/// A text field of the panel.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Field {
    Title,
    Matchup,
    Tags,
    Notes,
    Time,
    /// The step's frame: the exact value behind the time.
    Frame,
    Supply,
    Note,
    /// Where the step's building goes.
    Place,
    /// The frames and seconds calculator (nothing of the file).
    Calc,
    /// A key of the database format, kept as written in the file
    /// (several values are shown separated by commas).
    Key(&'static str),
}

/// Groups of the palette.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Group {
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
pub(crate) enum Hit {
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
    /// The Map tab: the list of maps, one of them (its place in the table), and each player's start
    /// location by its number.
    MapList,
    MapPick(usize),
    OwnBase(u8),
    EnemyBase(u8),
    /// Shows the build order, or its step chosen, on the big map: the minimap, and a button.
    Minimap,
    OpenMap,
    /// Anywhere else in the panel.
    Panel,
}

/// Tabs of the panel. Steps comes first and is open by default: it is where
/// a build order is written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tab {
    Steps,
    Map,
    Properties,
    Help,
}

impl Tab {
    const ALL: [Tab; 4] = [Tab::Steps, Tab::Map, Tab::Properties, Tab::Help];

    fn label(self) -> &'static str {
        let t = s::tr();
        match self {
            Tab::Steps => t.editor_tab_steps,
            Tab::Map => t.editor_tab_map,
            Tab::Properties => t.editor_tab_properties,
            Tab::Help => t.editor_tab_help,
        }
    }
}

/// What a key did to the field being edited.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum KeyResult {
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
pub(crate) struct Editor {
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
    pub db_copy: Option<buildorder_store::database::Database>,
    /// The tab shown.
    pub tab: Tab,
    /// The help, wrapped to the panel's width: text and kind (see [`HelpLine`]).
    pub help_lines: Vec<(String, HelpLine)>,
    /// Where the help comes from, shown above it.
    pub help_source: String,
    /// What was typed in the frames and seconds calculator.
    pub calc: String,
    /// The map chosen in the Map tab.
    pub map: MapChoice,
}

/// How a line of the help preview is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum HelpLine {
    Heading,
    Text,
    /// An empty line between paragraphs.
    Gap,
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
            map: MapChoice::default(),
        }
    }
}

/// Positions of the panel's parts, from [`layout()`].
#[derive(Default)]
pub(crate) struct Rects {
    pub panel: D2D_RECT_F,
    pub hits: Vec<(Hit, D2D_RECT_F)>,
    /// Section headings: text and the top of the section.
    headings: Vec<(String, f32)>,
    /// Read-only rows: label, value, top.
    rows: Vec<InfoRow>,
    /// The selected step's card: its icon, name, kind and rectangle.
    step_card: Option<StepCard>,
    /// Credits: label, names (one a line) and top.
    credits: Vec<Credit>,
    /// Scroll bar thumb, when the content is taller than the panel.
    pub thumb: Option<D2D_RECT_F>,
    /// A hint under a section: text and its rectangle.
    hints: Vec<(&'static str, D2D_RECT_F)>,
    /// Whether the edited player's steps follow the game's rules.
    rules: Option<Note>,
    /// Where the build order comes from: text, colour and rectangle.
    banner: Option<Note>,
    /// Warnings about the selected step: text, colour and rectangle.
    warnings: Vec<Note>,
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
    help: Vec<HelpRow>,
    help_source: Option<(String, f32)>,
    /// The map section of a replay: its lines and where each goes.
    map: Vec<(MapLine, D2D_RECT_F)>,
    /// The minimap and where it goes.
    minimap: Option<(Minimap, D2D_RECT_F)>,
    /// The Map tab: its labels, and what each of its buttons says.
    buttons: Vec<(&'static str, D2D_RECT_F)>,
    choices: Vec<plan::Choice>,
}

/// A read-only row of the panel.
struct InfoRow {
    label: &'static str,
    value: String,
    top: f32,
}

/// The selected step's card.
struct StepCard {
    item: Item,
    name: String,
    kind: String,
    rect: D2D_RECT_F,
}

/// A credits line: its label and the names under it.
struct Credit {
    label: &'static str,
    names: Vec<String>,
    top: f32,
}

/// A coloured message in a box.
struct Note {
    text: String,
    color: u32,
    rect: D2D_RECT_F,
}

/// A line of the map section of a replay's panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MapLine {
    text: String,
    kind: MapLineKind,
}

/// How a line of the map section is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MapLineKind {
    /// The section's heading.
    Heading,
    /// The map's name.
    Title,
    /// A part of the section (a player's scouting...).
    Subheading,
    /// Ordinary text.
    Text,
    /// A limit of the data, worth noticing.
    Caveat,
}

impl MapLine {
    fn new(text: String, kind: MapLineKind) -> Self {
        MapLine { text, kind }
    }

    fn heading(text: &str) -> Self {
        MapLine::new(text.to_owned(), MapLineKind::Heading)
    }

    fn text(text: impl Into<String>) -> Self {
        MapLine::new(text.into(), MapLineKind::Text)
    }
}

/// A line of the help preview.
struct HelpRow {
    text: String,
    line: HelpLine,
    rect: D2D_RECT_F,
}

/// A player of the editor's list.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SidePlayer {
    /// Name (a generic one when the replay has none), race and colour.
    pub label: PlayerLabel,
    /// A reference line from the database, not edited here.
    pub reference: bool,
}

/// What the palette shows besides its items (see `App::palette_context`).
#[derive(Default, Clone)]
pub(crate) struct PaletteContext {
    /// Frame a step added now would get.
    pub at: u32,
    pub avail: Vec<(Item, Availability)>,
    /// Players the viewer shows.
    pub players: Vec<SidePlayer>,
    /// The player being edited.
    pub side: usize,
    /// Steps of the edited player that break the game's rules (item and
    /// time); `None` for a line that is not edited here.
    pub rules: Option<Vec<String>>,
    /// Number of each step of the player being edited (see `Options::numbers`).
    pub numbers: Vec<u32>,
    /// Colour of the player being edited.
    pub tint: u32,
    /// Worker of the player being edited (the scouting step's icon).
    pub worker: Option<UnitType>,
}

/// Items of a race in a group of the palette, in the order of the tables.
pub(crate) fn palette(race: Race, group: Group) -> Vec<Item> {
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
pub(crate) fn value(f: &BoFile, side: &BoFile, step: Option<usize>, field: Field) -> String {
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
        Field::Place => st.and_then(|s| s.place).map_or(String::new(), |p| p.name().to_owned()),
        Field::Calc => String::new(),
        Field::Key(k) => f.values(k).collect::<Vec<_>>().join(&format!("{} ", key_separator(k))),
    }
}

/// The calculator's answer for what was typed: frames ("200"), seconds
/// ("8.4s", "8,4 s") or a clock ("1:30"); both ways, at 42 ms a frame.
pub(crate) fn calc_answer(text: &str) -> Option<String> {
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
    let shown = format!("{} s", s::decimal(secs, 1));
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
        Item::Upgrade(_) => t.kind_upgrade,
    }
}

/// What is under the pointer.
pub(crate) fn hit(r: &Rects, x: f32, y: f32) -> Option<Hit> {
    let p = r.panel;
    if !(x >= p.left && x < p.right && y >= p.top && y < p.bottom) {
        return None;
    }
    let found = r.hits.iter().find(|(_, b)| x >= b.left && x < b.right && y >= b.top && y < b.bottom).map(|(h, _)| *h);
    Some(found.unwrap_or(Hit::Panel))
}

/// Rectangle of a field, if it is laid out.
pub(crate) fn field_rect(r: &Rects, field: Field) -> Option<D2D_RECT_F> {
    r.hits.iter().find(|(h, _)| *h == Hit::Field(field)).map(|(_, b)| *b)
}

impl Editor {}

/// The field after another one, in the panel's order (Tab).
pub(crate) fn next_field(field: Field, has_step: bool) -> Option<Field> {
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

#[cfg(test)]
mod tests {
    use replay::ids::TechType;
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_BACK, VK_DELETE, VK_END, VK_HOME, VK_LEFT, VK_RETURN, VK_S};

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
        assert!(units.contains(&Item::Unit(UnitType::PROBE)) && !units.contains(&Item::Unit(UnitType::SCV)));
        assert!(!palette(Race::Terran, Group::Units).contains(&Item::Unit(UnitType::NUCLEAR_MISSILE)));
        assert!(palette(Race::Zerg, Group::Buildings).contains(&Item::Building(UnitType::SPAWNING_POOL)));
        assert!(palette(Race::Terran, Group::Research).contains(&Item::Tech(TechType::STIM_PACKS)));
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
