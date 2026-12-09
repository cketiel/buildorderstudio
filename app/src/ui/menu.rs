//! Menus: the commands of the application and the menus that hold them.
//!
//! The menu bar is drawn by the window (see `shell`), in the same style as the
//! rest; each menu opens as a native popup menu (dark, see [`enable_dark`]).
//! Two more menus drop down from toolbar buttons when the toolbar is short of
//! room: the filters, and the view and orientation.
//! Some commands only reserve their place in the menus for now: running them
//! shows a notice in the status bar.

use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCSTR, PWSTR, w};

use std::path::PathBuf;

use replay::header::Race;

use crate::i18n::{self, Lang};
use crate::strings as s;
use crate::ui::layout::{Options, Orientation, ViewMode};
use crate::ui::view::{Filter, TIME_LIMITS};

/// Something the user can ask for from a menu or a shortcut.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Command {
    New,
    Open,
    Save,
    SaveAs,
    Print,
    PrintPreview,
    Close,
    Exit,
    StudyNew,
    StudyOpen,
    StudySave,
    StudySaveAs,
    StudyAdd,
    StudyClose,
    View(ViewMode),
    Orientation(Orientation),
    Toggle(Filter),
    Durations,
    /// Shows or hides the queue and click marks.
    Queues,
    Scouting,
    /// Time limit, as an index into [`TIME_LIMITS`].
    TimeLimit(usize),
    /// Opens the dialog to show up to any time or the first steps.
    Range,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Language(Lang),
    Shortcuts,
    About,
    /// Chooses the folder the explorer shows.
    ChangeFolder,
    /// Opens the active document in another window.
    NewWindow,
    /// Shows or hides the side bar.
    Explorer,
    /// Reads the explorer's folders again.
    Refresh,
    /// A file of the recent files list (index into it).
    Recent(usize),
    /// Saves the build order of a player of the active document (index).
    SavePlayer(usize),
    Undo,
    Redo,
    /// Deletes the selected step of a build order.
    DeleteStep,
    /// Shows or hides the build order editor.
    Editor,
    /// Starts a new build order for a race.
    NewBo(Race),
    /// Creates a study for a race, or for any race (`None`).
    StudyNewFor(Option<Race>),
    /// Packs the study and its build orders into one `.bosz` file.
    StudyExport,
    /// Shows the Study panel.
    ShowStudy,
    /// Shows the Database panel.
    ShowDatabase,
    /// Downloads the official database, or its update.
    DbDownload,
    /// Adds the active build order to the user's database.
    DbAddMine,
    /// Adds the build order selected in the Database panel to the study.
    DbAddToStudy,
    /// Opens the suggestion form of the official database.
    DbSuggest,
    /// Shows the user's database folder in Windows Explorer.
    DbOpenFolder,
    /// Adds the opponent to the active build order.
    AddOpponent,
    /// Adds an existing `.bo` file to the open study.
    StudyAddExisting,
    /// Creates a new build order in the open study.
    StudyAddNew,
    /// Adds the build order of a replay to the open study.
    StudyAddReplay,
    /// Works out the step times of a build order written by hand again.
    Retime,
    /// Adds a variation after the selected step and opens it.
    VarAdd,
    /// The open variation leaves the main line after the selected step.
    VarBranch,
    /// The open variation becomes the main line.
    VarPromote,
    /// Deletes the open variation and its sub-variations.
    VarDelete,
    /// Packs the open build order as a proposal file.
    ProposalExport,
    /// Reads a proposal file into a database copy.
    ProposalImport,
    /// Lists build orders without help in a database copy.
    MissingHelp,
    /// Opens the help page of the open build order, in the interface language.
    EditHelp,
    /// Tells which build order each player of a folder of replays followed.
    Identify,
    /// Suggests corrections to the open line from a folder of replays.
    SuggestCorrections,
    /// Sends the open build order to the official database as a pull request.
    ProposeOfficial,
    /// Signs in to GitHub (device flow).
    GitHubSignIn,
    /// Forgets the GitHub sign-in.
    GitHubSignOut,
    /// Lists the user's proposals to the official database and where they stand.
    MyProposals,
    /// Sends the open build order with a key given by a maintainer.
    ProposeWithKey,
    /// Forgets the saved key.
    KeyForget,
}

/// Commands with a fixed menu ID, in ID order from [`FIRST_ID`].
const FIXED: [Command; 66] = [
    Command::New,
    Command::Open,
    Command::Save,
    Command::SaveAs,
    Command::Print,
    Command::PrintPreview,
    Command::Close,
    Command::Exit,
    Command::StudyNew,
    Command::StudyOpen,
    Command::StudySave,
    Command::StudySaveAs,
    Command::StudyAdd,
    Command::StudyClose,
    Command::View(ViewMode::Common),
    Command::View(ViewMode::Separate),
    Command::Orientation(Orientation::Vertical),
    Command::Orientation(Orientation::Horizontal),
    Command::Toggle(Filter::Workers),
    Command::Toggle(Filter::Units),
    Command::Toggle(Filter::Buildings),
    Command::Toggle(Filter::Research),
    Command::Toggle(Filter::Cancelled),
    Command::Toggle(Filter::Failed),
    Command::Durations,
    Command::Queues,
    Command::Scouting,
    Command::Range,
    Command::ZoomIn,
    Command::ChangeFolder,
    Command::NewWindow,
    Command::Explorer,
    Command::Refresh,
    Command::Undo,
    Command::Redo,
    Command::DeleteStep,
    Command::Editor,
    Command::StudyExport,
    Command::ShowStudy,
    Command::ShowDatabase,
    Command::DbDownload,
    Command::DbAddMine,
    Command::DbAddToStudy,
    Command::DbSuggest,
    Command::DbOpenFolder,
    Command::AddOpponent,
    Command::StudyAddExisting,
    Command::StudyAddNew,
    Command::StudyAddReplay,
    Command::Retime,
    Command::VarAdd,
    Command::VarBranch,
    Command::VarPromote,
    Command::VarDelete,
    Command::ProposalExport,
    Command::ProposalImport,
    Command::MissingHelp,
    Command::EditHelp,
    Command::Identify,
    Command::SuggestCorrections,
    Command::ProposeOfficial,
    Command::GitHubSignIn,
    Command::GitHubSignOut,
    Command::MyProposals,
    Command::ProposeWithKey,
    Command::KeyForget,
];
const FIRST_ID: u32 = 100;
const ZOOM_OUT_ID: u32 = 200;
const ZOOM_RESET_ID: u32 = 201;
const SHORTCUTS_ID: u32 = 202;
const ABOUT_ID: u32 = 203;
const TIME_LIMIT_ID: u32 = 300;
const LANGUAGE_ID: u32 = 400;
const RECENT_ID: u32 = 500;
const SAVE_PLAYER_ID: u32 = 600;
const NEW_BO_ID: u32 = 700;
const STUDY_RACE_ID: u32 = 800;
/// Races a build order can be started for, in menu order.
const RACES: [Race; 3] = [Race::Protoss, Race::Terran, Race::Zerg];
/// Most players a replay has.
const MAX_PLAYERS: usize = 12;

impl Command {
    /// Menu item ID of the command (never 0).
    pub fn id(self) -> u32 {
        match self {
            Command::ZoomOut => ZOOM_OUT_ID,
            Command::ZoomReset => ZOOM_RESET_ID,
            Command::Shortcuts => SHORTCUTS_ID,
            Command::About => ABOUT_ID,
            Command::TimeLimit(i) => TIME_LIMIT_ID + i as u32,
            Command::Language(l) => LANGUAGE_ID + Lang::ALL.iter().position(|&x| x == l).unwrap_or(0) as u32,
            Command::Recent(i) => RECENT_ID + i as u32,
            Command::SavePlayer(i) => SAVE_PLAYER_ID + i as u32,
            Command::NewBo(r) => NEW_BO_ID + RACES.iter().position(|&x| x == r).unwrap_or(0) as u32,
            Command::StudyNewFor(r) => STUDY_RACE_ID + r.and_then(|r| RACES.iter().position(|&x| x == r)).unwrap_or(RACES.len()) as u32,
            c => FIRST_ID + FIXED.iter().position(|&x| x == c).unwrap_or(0) as u32,
        }
    }

    /// Command of a menu item ID.
    pub fn from_id(id: u32) -> Option<Command> {
        match id {
            ZOOM_OUT_ID => Some(Command::ZoomOut),
            ZOOM_RESET_ID => Some(Command::ZoomReset),
            SHORTCUTS_ID => Some(Command::Shortcuts),
            ABOUT_ID => Some(Command::About),
            _ if (TIME_LIMIT_ID..TIME_LIMIT_ID + TIME_LIMITS.len() as u32).contains(&id) => {
                Some(Command::TimeLimit((id - TIME_LIMIT_ID) as usize))
            }
            _ if (LANGUAGE_ID..LANGUAGE_ID + Lang::ALL.len() as u32).contains(&id) => {
                Some(Command::Language(Lang::ALL[(id - LANGUAGE_ID) as usize]))
            }
            _ if (RECENT_ID..RECENT_ID + crate::settings::MAX_RECENT as u32).contains(&id) => {
                Some(Command::Recent((id - RECENT_ID) as usize))
            }
            _ if (SAVE_PLAYER_ID..SAVE_PLAYER_ID + MAX_PLAYERS as u32).contains(&id) => {
                Some(Command::SavePlayer((id - SAVE_PLAYER_ID) as usize))
            }
            _ if (NEW_BO_ID..NEW_BO_ID + RACES.len() as u32).contains(&id) => Some(Command::NewBo(RACES[(id - NEW_BO_ID) as usize])),
            _ if (STUDY_RACE_ID..=STUDY_RACE_ID + RACES.len() as u32).contains(&id) => {
                Some(Command::StudyNewFor(RACES.get((id - STUDY_RACE_ID) as usize).copied()))
            }
            _ => FIXED.get(id.checked_sub(FIRST_ID)? as usize).copied(),
        }
    }

    /// Menu text of the command, with its `&` mnemonic.
    pub fn text(self) -> String {
        let t = s::tr();
        match self {
            Command::New => t.cmd_new.into(),
            Command::Open => t.cmd_open.into(),
            Command::Save => t.cmd_save.into(),
            Command::SaveAs => t.cmd_save_as.into(),
            Command::Print => t.cmd_print.into(),
            Command::PrintPreview => t.cmd_print_preview.into(),
            Command::Close => t.cmd_close.into(),
            Command::Exit => t.cmd_exit.into(),
            Command::StudyNew => t.cmd_study_new.into(),
            Command::StudyOpen => t.cmd_study_open.into(),
            Command::StudySave => t.cmd_study_save.into(),
            Command::StudySaveAs => t.cmd_study_save_as.into(),
            Command::StudyAdd => t.cmd_study_add.into(),
            Command::StudyClose => t.cmd_study_close.into(),
            Command::View(ViewMode::Common) => t.cmd_view_common.into(),
            Command::View(ViewMode::Separate) => t.cmd_view_separate.into(),
            Command::Orientation(Orientation::Vertical) => t.cmd_vertical.into(),
            Command::Orientation(Orientation::Horizontal) => t.cmd_horizontal.into(),
            Command::Toggle(Filter::Workers) => t.filter_workers.into(),
            Command::Toggle(Filter::Units) => t.filter_units.into(),
            Command::Toggle(Filter::Buildings) => t.filter_buildings.into(),
            Command::Toggle(Filter::Research) => t.filter_research.into(),
            Command::Toggle(Filter::Cancelled) => t.filter_cancelled.into(),
            Command::Toggle(Filter::Failed) => t.filter_failed.into(),
            Command::Durations => t.cmd_durations.into(),
            Command::Queues => t.cmd_queues.into(),
            Command::Scouting => t.cmd_scouting.into(),
            Command::Range => t.cmd_range.into(),
            Command::TimeLimit(i) => s::time_limit(TIME_LIMITS[i]),
            Command::ZoomIn => t.cmd_zoom_in.into(),
            Command::ZoomOut => t.cmd_zoom_out.into(),
            Command::ZoomReset => t.cmd_zoom_reset.into(),
            Command::Language(l) => l.native_name().into(),
            Command::Shortcuts => t.cmd_shortcuts.into(),
            Command::About => s::about_command(),
            Command::ChangeFolder => t.cmd_change_folder.into(),
            Command::NewWindow => t.cmd_new_window.into(),
            Command::Explorer => t.cmd_explorer.into(),
            Command::Refresh => t.cmd_refresh.into(),
            // The menu shows the file's path instead (see `entries`).
            Command::Recent(i) | Command::SavePlayer(i) => format!("&{}", i + 1),
            Command::Undo => t.cmd_undo.into(),
            Command::Redo => t.cmd_redo.into(),
            Command::DeleteStep => t.cmd_delete_step.into(),
            Command::Editor => t.cmd_editor.into(),
            Command::NewBo(r) => format!("&{}", crate::ui::shell::race_name(r)),
            Command::StudyNewFor(Some(r)) => format!("&{}", crate::ui::shell::race_name(r)),
            Command::StudyNewFor(None) => t.cmd_study_any_race.into(),
            Command::StudyExport => t.cmd_study_export.into(),
            Command::ShowStudy => t.cmd_show_study.into(),
            Command::ShowDatabase => t.cmd_show_database.into(),
            Command::DbDownload => t.cmd_db_download.into(),
            Command::DbAddMine => t.cmd_db_add_mine.into(),
            Command::DbAddToStudy => t.cmd_db_add_to_study.into(),
            Command::DbSuggest => t.cmd_db_suggest.into(),
            Command::DbOpenFolder => t.cmd_db_open_folder.into(),
            Command::AddOpponent => t.editor_add_opponent.replace("+ ", "").replacen("", "&", 1),
            Command::StudyAddExisting => t.cmd_study_add_existing.into(),
            Command::StudyAddNew => t.cmd_study_add_new.into(),
            Command::StudyAddReplay => t.cmd_study_add_replay.into(),
            Command::Retime => t.cmd_retime.into(),
            Command::VarAdd => t.cmd_var_add.into(),
            Command::VarBranch => t.cmd_var_branch.into(),
            Command::VarPromote => t.cmd_var_promote.into(),
            Command::VarDelete => t.cmd_var_delete.into(),
            Command::ProposalExport => t.cmd_proposal_export.into(),
            Command::ProposalImport => t.cmd_proposal_import.into(),
            Command::MissingHelp => t.cmd_missing_help.into(),
            Command::EditHelp => t.cmd_edit_help.into(),
            Command::Identify => t.cmd_identify.into(),
            Command::SuggestCorrections => t.cmd_suggest.into(),
            Command::ProposeOfficial => t.cmd_propose_official.into(),
            Command::GitHubSignIn => t.cmd_github_sign_in.into(),
            Command::GitHubSignOut => t.cmd_github_sign_out.into(),
            Command::MyProposals => t.cmd_my_proposals.into(),
            Command::ProposeWithKey => t.cmd_propose_key.into(),
            Command::KeyForget => t.cmd_key_forget.into(),
        }
    }

    /// Keyboard shortcut shown next to the command. Language-neutral.
    pub fn shortcut(self) -> &'static str {
        match self {
            Command::New => "Ctrl+N",
            Command::Open => "Ctrl+O",
            Command::Save => "Ctrl+S",
            Command::SaveAs => "Ctrl+Shift+S",
            Command::Print => "Ctrl+P",
            Command::Close => "Ctrl+W",
            Command::Exit => "Alt+F4",
            Command::View(_) => "V",
            Command::Orientation(_) => "O",
            Command::Toggle(Filter::Workers) => "W",
            Command::Toggle(Filter::Units) => "U",
            Command::Toggle(Filter::Buildings) => "B",
            Command::Toggle(Filter::Research) => "R",
            Command::Toggle(Filter::Cancelled) => "C",
            Command::Toggle(Filter::Failed) => "F",
            Command::Durations => "D",
            Command::Range => "T",
            Command::ZoomIn => "+",
            Command::ZoomOut => "−",
            Command::ZoomReset => "0",
            Command::Shortcuts => "F1",
            Command::Explorer => "Ctrl+B",
            Command::Refresh => "F5",
            Command::Undo => "Ctrl+Z",
            Command::Redo => "Ctrl+Y",
            Command::DeleteStep => "Del",
            Command::Editor => "F4",
            _ => "",
        }
    }

    /// The command only reserves its place for now.
    pub fn is_planned(self) -> bool {
        matches!(self, Command::PrintPreview | Command::MyProposals)
    }
}

/// The menus of the menu bar, in order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Menu {
    File,
    Edit,
    Study,
    View,
    Language,
    Help,
    /// Drop-down of the toolbar's filters.
    Filters,
    /// Drop-down of the toolbar's view and orientation.
    Layout,
    /// The races, to choose the one of a new study.
    StudyRace,
    Database,
    /// What to add to the study: an existing build order, a new one, a replay's.
    StudyAdd,
}

impl Menu {
    pub const ALL: [Menu; 7] = [Menu::File, Menu::Edit, Menu::Study, Menu::Database, Menu::View, Menu::Language, Menu::Help];

    /// Title with its `&` mnemonic.
    pub fn title(self) -> &'static str {
        let t = s::tr();
        match self {
            Menu::File => t.menu_file,
            Menu::Edit => t.menu_edit,
            Menu::Study => t.menu_study,
            Menu::View => t.menu_view,
            Menu::Language => t.menu_language,
            Menu::Help => t.menu_help,
            Menu::Filters => t.filters,
            Menu::Layout => t.menu_view,
            Menu::StudyRace => t.cmd_study_new,
            Menu::StudyAdd => t.cmd_study_add,
            Menu::Database => t.menu_database,
        }
    }

    /// Menu opened by Alt and a letter, if any.
    pub fn from_mnemonic(c: char) -> Option<Menu> {
        Menu::ALL.into_iter().find(|m| mnemonic(m.title()).is_some_and(|k| k.eq_ignore_ascii_case(&c)))
    }
}

/// Letter after the `&` of a menu text.
pub fn mnemonic(text: &str) -> Option<char> {
    text.split_once('&').and_then(|(_, rest)| rest.chars().next())
}

/// Menu text without its `&` mnemonic marker.
pub fn plain(text: &str) -> String {
    text.replacen('&', "", 1)
}

/// What the menus need to know to show checks and disabled items.
pub struct State {
    pub options: Options,
    /// The view actually shown (columns when the common one is not possible).
    pub shown: ViewMode,
    pub has_doc: bool,
    pub sidebar: bool,
    pub recent: Vec<PathBuf>,
    pub can_undo: bool,
    pub can_redo: bool,
    /// A step of a build order is selected.
    pub has_step: bool,
    /// The active document is a build order (the editor applies to it).
    pub is_bo: bool,
    pub editor: bool,
    /// A study is open.
    pub study: bool,
    /// The active build order already holds two players.
    pub two_players: bool,
    /// A variation is open next to the main line.
    pub variation: bool,
    /// The player being edited can be changed (not a reference line).
    pub editable: bool,
}

/// An entry of a menu, before it becomes a native menu.
enum Entry {
    Item {
        command: Command,
        checked: bool,
        radio: bool,
        enabled: bool,
    },
    /// An item whose text is a file path (recent files).
    Path {
        command: Command,
        text: String,
    },
    Sub {
        text: String,
        entries: Vec<Entry>,
    },
    /// An item that cannot be chosen.
    Note(String),
    Separator,
}

fn item(command: Command) -> Entry {
    Entry::Item { command, checked: false, radio: false, enabled: true }
}

fn on(command: Command, enabled: bool) -> Entry {
    Entry::Item { command, checked: false, radio: false, enabled }
}

/// Collaborator work on the official database: off for now (the database is
/// updated by hand first).
const COLLAB: bool = false;

fn check(command: Command, checked: bool) -> Entry {
    Entry::Item { command, checked, radio: false, enabled: true }
}

fn radio(command: Command, checked: bool) -> Entry {
    Entry::Item { command, checked, radio: true, enabled: true }
}

/// Entries of a menu.
fn entries(menu: Menu, st: &State) -> Vec<Entry> {
    let o = &st.options;
    let t = s::tr();
    match menu {
        Menu::File => vec![
            item(Command::New),
            item(Command::Open),
            Entry::Sub { text: t.cmd_recent.into(), entries: recent(st) },
            Entry::Separator,
            item(Command::ChangeFolder),
            Entry::Separator,
            Entry::Item { command: Command::Save, checked: false, radio: false, enabled: st.has_doc },
            Entry::Item { command: Command::SaveAs, checked: false, radio: false, enabled: st.has_doc },
            Entry::Separator,
            on(Command::Print, st.has_doc),
            on(Command::PrintPreview, false),
            Entry::Separator,
            Entry::Item { command: Command::NewWindow, checked: false, radio: false, enabled: st.has_doc },
            Entry::Item { command: Command::Close, checked: false, radio: false, enabled: st.has_doc },
            item(Command::Exit),
        ],
        Menu::Edit => vec![
            Entry::Item { command: Command::Undo, checked: false, radio: false, enabled: st.can_undo },
            Entry::Item { command: Command::Redo, checked: false, radio: false, enabled: st.can_redo },
            Entry::Separator,
            Entry::Item { command: Command::DeleteStep, checked: false, radio: false, enabled: st.has_step && st.editable },
            Entry::Separator,
            Entry::Item { command: Command::AddOpponent, checked: false, radio: false, enabled: st.is_bo && !st.two_players },
            Entry::Item { command: Command::Retime, checked: false, radio: false, enabled: st.is_bo && st.editable },
            Entry::Separator,
            Entry::Item { command: Command::VarAdd, checked: false, radio: false, enabled: st.is_bo && !st.two_players },
            Entry::Item { command: Command::VarBranch, checked: false, radio: false, enabled: st.variation && st.has_step },
            Entry::Item { command: Command::VarPromote, checked: false, radio: false, enabled: st.variation },
            Entry::Item { command: Command::VarDelete, checked: false, radio: false, enabled: st.variation },
        ],
        Menu::Study => vec![
            item(Command::StudyNew),
            item(Command::StudyOpen),
            item(Command::ShowStudy),
            Entry::Separator,
            Entry::Item { command: Command::StudySave, checked: false, radio: false, enabled: st.study },
            Entry::Item { command: Command::StudySaveAs, checked: false, radio: false, enabled: st.study },
            Entry::Item { command: Command::StudyExport, checked: false, radio: false, enabled: st.study },
            Entry::Separator,
            Entry::Item { command: Command::StudyAddExisting, checked: false, radio: false, enabled: st.study },
            Entry::Item { command: Command::StudyAddNew, checked: false, radio: false, enabled: st.study },
            Entry::Item { command: Command::StudyAddReplay, checked: false, radio: false, enabled: st.study },
            Entry::Separator,
            Entry::Item { command: Command::StudyClose, checked: false, radio: false, enabled: st.study },
        ],
        Menu::Database => vec![
            item(Command::ShowDatabase),
            item(Command::DbDownload),
            Entry::Separator,
            Entry::Item { command: Command::DbAddMine, checked: false, radio: false, enabled: st.is_bo },
            on(Command::DbAddToStudy, COLLAB),
            on(Command::DbSuggest, COLLAB && st.is_bo),
            on(Command::ProposeOfficial, COLLAB && st.is_bo),
            on(Command::ProposeWithKey, COLLAB && st.is_bo),
            on(Command::ProposalExport, COLLAB && st.is_bo),
            Entry::Item { command: Command::EditHelp, checked: false, radio: false, enabled: st.is_bo },
            on(Command::SuggestCorrections, COLLAB && st.is_bo),
            Entry::Separator,
            on(Command::ProposalImport, COLLAB),
            on(Command::MissingHelp, COLLAB),
            item(Command::Identify),
            Entry::Separator,
            on(Command::MyProposals, false),
            on(Command::GitHubSignIn, COLLAB),
            on(Command::GitHubSignOut, COLLAB),
            on(Command::KeyForget, COLLAB),
            Entry::Separator,
            item(Command::DbOpenFolder),
        ],
        Menu::StudyAdd => vec![item(Command::StudyAddExisting), item(Command::StudyAddNew), item(Command::StudyAddReplay)],
        Menu::StudyRace => {
            let mut v = vec![Entry::Note(t.study_race.into()), Entry::Separator];
            v.extend(RACES.into_iter().map(|r| item(Command::StudyNewFor(Some(r)))));
            v.push(Entry::Separator);
            v.push(item(Command::StudyNewFor(None)));
            v
        }
        Menu::View => {
            let common = st.shown == ViewMode::Common;
            let mut limits: Vec<Entry> =
                (0..TIME_LIMITS.len()).map(|i| radio(Command::TimeLimit(i), o.step_limit == 0 && o.time_limit == TIME_LIMITS[i])).collect();
            limits.push(Entry::Separator);
            limits.push(on(Command::Range, st.has_doc));
            vec![
                check(Command::Explorer, st.sidebar),
                Entry::Item { command: Command::Editor, checked: st.editor && st.is_bo, radio: false, enabled: st.is_bo },
                item(Command::Refresh),
                Entry::Separator,
                radio(Command::View(ViewMode::Common), common),
                radio(Command::View(ViewMode::Separate), !common),
                Entry::Separator,
                radio(Command::Orientation(Orientation::Vertical), o.orientation == Orientation::Vertical),
                radio(Command::Orientation(Orientation::Horizontal), o.orientation == Orientation::Horizontal),
                Entry::Separator,
                check(Command::Toggle(Filter::Workers), o.workers),
                check(Command::Toggle(Filter::Units), o.units),
                check(Command::Toggle(Filter::Buildings), o.buildings),
                check(Command::Toggle(Filter::Research), o.research),
                check(Command::Toggle(Filter::Cancelled), o.cancelled),
                check(Command::Toggle(Filter::Failed), o.failed),
                Entry::Separator,
                check(Command::Durations, o.durations),
                check(Command::Queues, o.queues),
                check(Command::Scouting, o.scouting),
                Entry::Sub { text: t.cmd_time_limit.into(), entries: limits },
                Entry::Separator,
                on(Command::ZoomIn, st.has_doc),
                on(Command::ZoomOut, st.has_doc),
                on(Command::ZoomReset, st.has_doc),
            ]
        }
        Menu::Language => Lang::ALL.into_iter().map(|l| radio(Command::Language(l), i18n::active() == l)).collect(),
        Menu::Help => vec![item(Command::Shortcuts), Entry::Separator, item(Command::About)],
        Menu::Filters => vec![
            check(Command::Toggle(Filter::Workers), o.workers),
            check(Command::Toggle(Filter::Units), o.units),
            check(Command::Toggle(Filter::Buildings), o.buildings),
            check(Command::Toggle(Filter::Research), o.research),
            Entry::Separator,
            check(Command::Toggle(Filter::Cancelled), o.cancelled),
            check(Command::Toggle(Filter::Failed), o.failed),
        ],
        Menu::Layout => {
            let common = st.shown == ViewMode::Common;
            vec![
                radio(Command::View(ViewMode::Common), common),
                radio(Command::View(ViewMode::Separate), !common),
                Entry::Separator,
                radio(Command::Orientation(Orientation::Vertical), o.orientation == Orientation::Vertical),
                radio(Command::Orientation(Orientation::Horizontal), o.orientation == Orientation::Horizontal),
            ]
        }
    }
}

/// Entries of the recent files menu.
fn recent(st: &State) -> Vec<Entry> {
    if st.recent.is_empty() {
        return vec![Entry::Note(s::tr().cmd_recent_empty.into())];
    }
    st.recent
        .iter()
        .enumerate()
        // "&1 C:\…\game.rep": the number is the menu key; a & in the path is doubled.
        .map(|(i, p)| Entry::Path {
            command: Command::Recent(i),
            text: format!("&{}  {}", (i + 1) % 10, p.display().to_string().replace('&', "&&")),
        })
        .collect()
}

/// Builds the native popup menu of a menu. The caller destroys it.
pub fn build(menu: Menu, st: &State) -> HMENU {
    fill(&entries(menu, st))
}

fn fill(entries: &[Entry]) -> HMENU {
    unsafe {
        let Ok(h) = CreatePopupMenu() else { return HMENU::default() };
        for (pos, e) in entries.iter().enumerate() {
            let mut mii = MENUITEMINFOW { cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32, ..Default::default() };
            let mut text: Vec<u16>;
            match e {
                Entry::Separator => {
                    mii.fMask = MIIM_FTYPE;
                    mii.fType = MFT_SEPARATOR;
                    text = Vec::new();
                }
                Entry::Item { command, checked, radio, enabled } => {
                    let label = match command.shortcut() {
                        "" => command.text(),
                        k => format!("{}\t{k}", command.text()),
                    };
                    text = label.encode_utf16().chain([0]).collect();
                    mii.fMask = MIIM_ID | MIIM_STRING | MIIM_FTYPE | MIIM_STATE;
                    mii.fType = if *radio { MFT_RADIOCHECK } else { MFT_STRING };
                    mii.fState =
                        MENU_ITEM_STATE(if *checked { MFS_CHECKED.0 } else { 0 } | if *enabled { MFS_ENABLED.0 } else { MFS_DISABLED.0 });
                    mii.wID = command.id();
                }
                Entry::Path { command, text: label } => {
                    text = label.encode_utf16().chain([0]).collect();
                    mii.fMask = MIIM_ID | MIIM_STRING | MIIM_FTYPE;
                    mii.fType = MFT_STRING;
                    mii.wID = command.id();
                }
                Entry::Sub { text: label, entries } => {
                    text = label.encode_utf16().chain([0]).collect();
                    mii.fMask = MIIM_STRING | MIIM_SUBMENU;
                    mii.hSubMenu = fill(entries);
                }
                Entry::Note(label) => {
                    text = label.encode_utf16().chain([0]).collect();
                    mii.fMask = MIIM_STRING | MIIM_STATE;
                    mii.fState = MFS_DISABLED;
                }
            }
            if !text.is_empty() {
                mii.dwTypeData = PWSTR(text.as_mut_ptr());
            }
            let _ = InsertMenuItemW(h, pos as u32, true, &mii);
        }
        h
    }
}

/// Asks Windows to draw popup menus dark, to match the window.
///
/// It uses `SetPreferredAppMode` from `uxtheme.dll`, which Windows exports only
/// by ordinal (135) since Windows 10 1903. If it is missing the menus are
/// simply light.
pub fn enable_dark() {
    unsafe {
        let Ok(uxtheme) = LoadLibraryW(w!("uxtheme.dll")) else { return };
        // SAFETY: ordinal 135 is `PreferredAppMode SetPreferredAppMode(PreferredAppMode)`
        // and 136 is `void FlushMenuThemes()`.
        if let Some(set_mode) = GetProcAddress(uxtheme, PCSTR(135usize as *const u8)) {
            let set_mode: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(set_mode);
            set_mode(2); // ForceDark
        }
        if let Some(flush) = GetProcAddress(uxtheme, PCSTR(136usize as *const u8)) {
            let flush: unsafe extern "system" fn() = std::mem::transmute(flush);
            flush();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip() {
        let mut all: Vec<Command> = FIXED.to_vec();
        all.extend([Command::ZoomOut, Command::ZoomReset, Command::Shortcuts, Command::About]);
        all.extend((0..TIME_LIMITS.len()).map(Command::TimeLimit));
        all.extend(Lang::ALL.map(Command::Language));
        all.extend((0..crate::settings::MAX_RECENT).map(Command::Recent));
        all.extend((0..MAX_PLAYERS).map(Command::SavePlayer));
        all.extend(RACES.map(Command::NewBo));
        let mut ids = std::collections::HashSet::new();
        for c in all {
            assert_ne!(c.id(), 0);
            assert!(ids.insert(c.id()), "duplicate id for {c:?}");
            assert_eq!(Command::from_id(c.id()), Some(c));
        }
        assert_eq!(Command::from_id(0), None);
    }

    #[test]
    fn mnemonics_are_unique() {
        for lang in Lang::ALL {
            let c = lang.catalog();
            let titles = [c.menu_file, c.menu_edit, c.menu_study, c.menu_database, c.menu_view, c.menu_language, c.menu_help];
            let mut keys: Vec<char> = titles.iter().map(|t| mnemonic(t).expect("mnemonic").to_ascii_lowercase()).collect();
            keys.sort_unstable();
            keys.dedup();
            assert_eq!(keys.len(), titles.len(), "{}: repeated menu mnemonic", lang.code());
        }
    }
}
