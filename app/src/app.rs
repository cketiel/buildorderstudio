//! Application state and its reactions to user input.
//!
//! [`App`] lives in a thread-local slot on the window thread and is reached
//! through [`with_app`]. Window messages are translated into calls on it by
//! the `window` module.
//!
//! The window has two parts: the shell around (menus, side bar with the
//! explorer, tabs, status bar; see `shell`) and the viewer of the active
//! document (see `view`). Mouse positions are kept in window coordinates and
//! turned into viewer coordinates when the viewer needs them.
//!
//! | Module | Purpose |
//! | --- | --- |
//! | `commands` | Commands of the menus, the toolbar and the shortcuts |
//! | `files` | Opening, closing and saving documents; file details |
//! | `input` | The mouse and the keyboard |
//! | `map` | The big map of the active document |
//! | `maps_space` | The Maps space: the gallery, the open map and the downloads |
//! | `players_space` | The Players space: the rankings, the card and the replays |
//! | `render` | Drawing a frame |

mod commands;
mod files;
mod input;
mod map;
pub(crate) mod maps_space;
pub(crate) mod players_space;
mod render;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use replay::build_order::BuildOrder;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, KillTimer, SetTimer};

use crate::document::editing::Snapshot;
use crate::document::scene;
use crate::i18n::{self, Lang};
use crate::platform::gfx::{Gfx, rect};
use crate::services::game_art::GameArt;
use crate::services::library::Library;
use crate::settings::{self, Panel, Settings};
use crate::strings as s;
use crate::ui::editor::{self, Editor, Overview};
use crate::ui::explorer::{Explorer, Kind};
use crate::ui::layout::{self, Layout, Options};
use crate::ui::map_view::{self, Layers, MapState, Scene};
use crate::ui::maps::{self as ui_maps, MapsSpace};
use crate::ui::menu::Menu;
use crate::ui::players::{self as ui_players, PlayersSpace};
use crate::ui::shell::{self, Details, Hit};
use crate::ui::theme;
use crate::ui::view::{self, Button, Hover};
use buildorder::bo::BoFile;

pub(crate) const ZOOM_MIN: f32 = 0.25;
pub(crate) const ZOOM_MAX: f32 = 8.0;
/// Zoom factor of one wheel notch or key press.
pub(crate) const ZOOM_STEP: f32 = 1.25;
/// Scroll distance of one arrow key press, in logical pixels.
const ARROW_STEP: f32 = 80.0;
/// Speed of the scroll animation (exponential smoothing rate, per second).
const SCROLL_SMOOTHING: f32 = 18.0;
/// The first frames load fonts and glyphs, so their timing is not shown.
const WARMUP_FRAMES: u32 = 3;
/// Timer that clears the status bar notice.
pub(crate) const NOTICE_TIMER: usize = 1;
/// How long a notice stays in the status bar, in milliseconds.
const NOTICE_MS: u32 = 4000;

/// Something the window must do once the application state is released,
/// because it runs its own message loop (menus, dialogs, message boxes).
pub(crate) enum Deferred {
    /// Open a menu (of the menu bar or a toolbar drop-down).
    Menu(Menu),
    /// Show the Open dialog.
    OpenDialog,
    /// Show the folder picker for the replays folder.
    PickFolder,
    /// Show a message box: title and text.
    Message(String, String),
    /// Show the Save dialog for the build order of a player (index).
    SaveDialog(usize),
    /// Ask whether to save a changed build order before closing its tab.
    ConfirmClose(usize),
    /// Ask where to create a new study for a race (or any).
    StudyNewDialog(Option<replay::header::Race>),
    /// Ask for a study (`.bos` or `.bosz`) to open.
    StudyOpenDialog,
    /// Ask where to save a copy of the study (`.bos` or `.bosz`).
    StudySaveAsDialog,
    /// Ask where to export the study as one `.bosz` file.
    StudyExportDialog,
    /// Ask for a build order to add to the study.
    StudyAddDialog,
    /// Ask for a replay whose build order goes into the study.
    StudyAddReplayDialog,
    /// The system's Save dialog for the build order the Save dialog left
    /// waiting (`App::pending_save`): folder and file name suggested.
    SaveFileDialog(PathBuf, String),
    /// Ask where to save the file of a map: folder and file name suggested.
    MapSaveDialog(PathBuf, String),
    /// Ask where to save the replay of a game of the card of a player: folder and file name suggested.
    ReplaySaveDialog(Box<players::game::Game>, PathBuf, String),
    /// Ask where to save the open build order as a proposal file.
    ProposalExportDialog,
    /// Ask for a proposal file and the database copy it goes into.
    ProposalImportDialog,
    /// Ask for a database copy and list its missing help.
    MissingHelpDialog,
    /// Ask for a replay folder and a database copy, and identify the replays.
    IdentifyDialog,
    /// Ask for a replay folder and review the corrections it suggests for the open line.
    SuggestDialog,
    /// Sign in to GitHub and send the open build order as a pull request.
    ProposeOfficial,
    /// Sign in to GitHub.
    GitHubSignIn,
    /// List the user's proposals and where they stand.
    MyProposals,
    /// Send the open build order with a key.
    ProposeWithKey,
    /// Ask before changing an id everywhere in a database copy: root, old id, new id.
    RenameIdConfirm(PathBuf, String, String),
}

/// An open document (a replay, for now) and how it was being viewed.
pub(crate) struct Doc {
    /// Replay or build order.
    pub kind: Kind,
    pub bo: BuildOrder,
    /// The file of a build order, kept whole so saving it again loses nothing.
    pub file: Option<BoFile>,
    /// Title of a build order for the viewer's header (a replay's is its map).
    pub heading: Option<String>,
    pub path: PathBuf,
    pub file_name: String,
    /// Folder of the file, shown under the title.
    pub location: String,
    /// Number of each item among those of its kind (see `layout::ordinals`).
    pub ordinals: Vec<Vec<u16>>,
    /// Scroll offset and visible players while another tab is active.
    scroll: f32,
    visible: [bool; 8],
    /// Selected step of a build order (of the player being edited).
    pub selected: Option<usize>,
    /// Player of the build order being edited: 0 = its own, 1 = the opponent.
    pub side: usize,
    /// Variation shown next to the main line (its id), if one is open.
    pub variation: Option<String>,
    /// The build order has changes not saved yet.
    pub dirty: bool,
    pub undo: Vec<Snapshot>,
    pub redo: Vec<Snapshot>,
    /// A replay on a map of the table, with the times that matter to it.
    pub map: Option<maps::Game<'static>>,
    /// The map of a replay, to draw it.
    pub overview: Option<Rc<Overview>>,
    /// How its big map is being looked at.
    pub map_state: MapState,
}

impl Doc {
    pub(crate) fn new(
        kind: Kind,
        bo: BuildOrder,
        file: Option<BoFile>,
        path: PathBuf,
        file_name: String,
        location: String,
        ordinals: Vec<Vec<u16>>,
    ) -> Self {
        let heading = file.as_ref().map(|f| bo_heading(f, &bo, &file_name));
        Self {
            kind,
            bo,
            file,
            heading,
            path,
            file_name,
            location,
            ordinals,
            scroll: 0.0,
            visible: [true; 8],
            selected: None,
            side: 0,
            variation: None,
            dirty: false,
            undo: Vec::new(),
            redo: Vec::new(),
            map: None,
            overview: None,
            map_state: MapState::default(),
        }
    }

    /// Name on the tab: the file's, with a dot while there are unsaved changes.
    pub(crate) fn tab_title(&self) -> String {
        if self.dirty { format!("{} \u{25cf}", self.file_name) } else { self.file_name.clone() }
    }
}

/// What has the keyboard.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Focus {
    Tree,
    Viewer,
}

/// A drag in progress.
#[derive(Clone, Copy)]
pub(crate) enum Drag {
    /// The viewer's scroll bar thumb: initial pointer position along the
    /// timeline and initial scroll offset.
    Thumb(f32, f32),
    /// The tree's scroll bar thumb: initial pointer y and scroll offset.
    TreeThumb(f32, f32),
    /// The editor panel's scroll bar thumb: initial pointer y and scroll offset.
    EditorThumb(f32, f32),
    /// The thumb of the Maps space: initial pointer y and scroll offset.
    MapsThumb(f32, f32),
    /// The open map of the Maps space: the last pointer position.
    MapsPan((f32, f32)),
    /// The thumb of the Players space's list or card: initial pointer y and scroll offset.
    PlayersThumb { from: (f32, f32) },
    /// The splitter: initial pointer x and side bar width.
    Splitter(f32, f32),
    /// The editor's splitter: initial pointer x and editor width.
    EditorSplitter(f32, f32),
    /// A step of a build order (its event), from a pointer position along the
    /// timeline; it moves once the pointer has gone a few pixels.
    Step(usize, f32),
    /// The big map: the last pointer position, and whether it went far enough to be a drag.
    Pan { last: (f32, f32), moved: bool },
    /// The moment, on the time bar of the big map.
    Seek,
}

/// Size taken for a window that starts minimised, in logical pixels.
const FIRST_SIZE: (f32, f32) = (1280.0, 800.0);

#[expect(clippy::struct_excessive_bools, reason = "each flag is an independent part of the window's state")]
pub(crate) struct App {
    pub hwnd: HWND,
    pub gfx: Gfx,
    pub docs: Vec<Doc>,
    /// Index of the active tab in `docs`.
    pub active: usize,
    /// Last error opening a file, shown on the start page.
    pub error: Option<String>,
    pub options: Options,
    pub layout: Layout,
    /// Viewer header buttons, in viewer coordinates.
    pub buttons: Vec<Button>,
    /// Steps the view shows of each player of the active document.
    pub counts: Vec<u32>,
    /// Number of each step of the active document (see `Options::numbers`).
    pub numbers: Vec<Vec<u32>>,
    /// Everything around the viewer.
    pub shell: shell::Rects,
    pub settings: Settings,
    pub explorer: Explorer,
    /// Details of the file selected in the explorer.
    pub details: Option<Details>,
    /// Displayed scroll offset, in logical pixels.
    pub scroll: f32,
    /// Target of the scroll animation.
    pub scroll_target: f32,
    /// The client area the last time it had a size, in logical pixels.
    last_size: Cell<(f32, f32)>,
    /// Time of the last animation step.
    pub last_tick: Instant,
    /// What is under the pointer in the viewer.
    pub hover: Hover,
    /// What is under the pointer outside it.
    pub shell_hover: Option<Hit>,
    /// Pointer position, in logical window coordinates.
    pub mouse: (f32, f32),
    /// `TrackMouseEvent` is active, so `WM_MOUSELEAVE` will arrive.
    pub tracking_mouse: bool,
    pub drag: Option<Drag>,
    /// Where a dragged step would go.
    pub drop: Option<view::Drop>,
    pub focus: Focus,
    /// Process start, for the start-up time.
    pub started: Instant,
    pub startup_ms: Option<f64>,
    pub parse_ms: Option<f64>,
    /// Duration of the last frame (from `BeginDraw` to `EndDraw`).
    pub frame_ms: f64,
    /// Breakdown of the last frame: draw calls, `EndDraw` and `Present`, in ms.
    pub prof: [f64; 3],
    /// Frames drawn since the replay was opened.
    pub frames: u32,
    /// Card texts still to lay out (done after a frame has been presented).
    pub prewarm_pending: bool,
    /// Menu whose popup is open.
    pub menu_open: Option<Menu>,
    /// Temporary message in the status bar.
    pub notice: Option<String>,
    /// The build order editor panel and its layout.
    pub editor: Editor,
    pub editor_rects: editor::Rects,
    pub editor_hover: Option<editor::Hit>,
    /// The open study and the databases (Study and Database panels).
    pub library: Library,
    /// The Database panel's search box has the keyboard.
    pub search_focused: bool,
    /// The official database is being downloaded.
    pub downloading: bool,
    /// A dialog drawn over the window (saving, players), and what is under
    /// the pointer in it.
    pub dialog: Option<crate::ui::dialog::Dialog>,
    /// The answer to the unsaved-changes question, once given.
    pub confirm: Option<Answer>,
    pub dialog_hover: Option<crate::ui::dialog::Hit>,
    /// A build order waiting for the system's Save dialog to give its path.
    pub pending_save: Option<BoFile>,
    /// Folder of the open study that "Add from a replay" files into.
    pub study_target: Option<String>,
    /// What the big map shows of the active document, and where; `None` while it is not shown.
    pub scene: Option<Scene>,
    pub map_rects: map_view::Rects,
    pub map_hover: Option<map_view::Hit>,
    pub map_layers: Layers,
    /// What the form of distances of the big map shows.
    pub distances: map_view::DistanceChoice,
    /// The graphics of the installed game.
    pub art: GameArt,
    /// The Maps space, and what is under the pointer in it.
    pub maps: MapsSpace,
    pub maps_rects: ui_maps::Rects,
    pub maps_hover: Option<ui_maps::Hit>,
    /// The Players space, and what is under the pointer in it.
    pub players: PlayersSpace,
    pub players_rects: ui_players::Rects,
    pub players_hover: Option<ui_players::Hit>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Installs the application state for the current thread.
pub(crate) fn install(app: App) {
    APP.with(|cell| *cell.borrow_mut() = Some(app));
}

/// Runs `f` on the application state.
///
/// Returns `None` if the state does not exist yet or is already borrowed (a
/// re-entrant message, such as one Windows sends from inside another handler).
pub(crate) fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(f))
}

fn contains(r: &D2D_RECT_F, x: f32, y: f32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

impl App {
    /// Creates the state for a window with nothing open yet.
    pub(crate) fn new(hwnd: HWND, gfx: Gfx, started: Instant, settings: Settings) -> Self {
        let explorer = Explorer::new(explorer_roots(&settings));
        let mut library = Library::new();
        if let Some(p) = settings.study.clone()
            && library.open_study(&p).is_err()
        {
            library.close_study();
        }
        library.rebuild(settings.panel);
        let mut app = Self {
            hwnd,
            gfx,
            docs: Vec::new(),
            active: 0,
            error: None,
            options: Options::default(),
            layout: Layout::empty(),
            buttons: Vec::new(),
            counts: Vec::new(),
            numbers: Vec::new(),
            shell: shell::Rects::default(),
            settings,
            explorer,
            details: None,
            scroll: 0.0,
            scroll_target: 0.0,
            last_size: Cell::new(FIRST_SIZE),
            last_tick: Instant::now(),
            hover: Hover::None,
            shell_hover: None,
            mouse: (-1.0, -1.0),
            tracking_mouse: false,
            drag: None,
            drop: None,
            focus: Focus::Tree,
            started,
            startup_ms: None,
            parse_ms: None,
            frame_ms: 0.0,
            prof: [0.0; 3],
            frames: 0,
            prewarm_pending: false,
            menu_open: None,
            notice: None,
            editor: Editor::default(),
            editor_rects: editor::Rects::default(),
            editor_hover: None,
            library,
            search_focused: false,
            downloading: false,
            dialog: None,
            confirm: None,
            dialog_hover: None,
            pending_save: None,
            study_target: None,
            scene: None,
            map_rects: map_view::Rects::default(),
            map_hover: None,
            map_layers: Layers::default(),
            distances: map_view::DistanceChoice::default(),
            art: GameArt::default(),
            maps: MapsSpace::default(),
            maps_rects: ui_maps::Rects::default(),
            maps_hover: None,
            players: PlayersSpace::default(),
            players_rects: ui_players::Rects::default(),
            players_hover: None,
        };
        if app.settings.panel == Panel::Maps {
            app.open_maps();
        }
        if app.settings.panel == Panel::Players {
            app.open_players(true);
        }
        app
    }

    /// The active document.
    pub(crate) fn doc(&self) -> Option<&Doc> {
        self.docs.get(self.active)
    }

    /// Changes the interface language and remembers it.
    pub(crate) fn set_language(&mut self, lang: Lang) {
        i18n::set(lang);
        self.settings.lang = Some(lang);
        self.settings.save();
        self.gfx.reload_fonts();
        self.notice = None;
        self.update_details();
        self.relayout();
    }

    /// Makes the explorer show another folder and remembers it.
    pub(crate) fn set_folder(&mut self, path: PathBuf) {
        self.settings.replays_dir = if settings::same_path(&path, &settings::default_replays_dir()) { None } else { Some(path) };
        self.settings.save();
        self.explorer = Explorer::new(explorer_roots(&self.settings));
        self.details = None;
        self.show_panel(Panel::Explorer);
    }

    /// Shows a panel of the side bar.
    pub(crate) fn show_panel(&mut self, p: Panel) {
        let changed = self.settings.panel != p;
        self.settings.sidebar_visible = true;
        self.settings.panel = p;
        self.settings.save();
        if changed {
            self.library.selected = None;
            self.library.scroll = 0.0;
            self.search_focused = false;
        }
        if p == Panel::Maps {
            self.open_maps();
        }
        if p == Panel::Players {
            self.open_players(false);
        }
        self.relayout();
        self.rebuild_list();
        self.update_details();
        self.relayout();
    }

    /// Shows or hides the side bar.
    pub(crate) fn toggle_sidebar(&mut self) {
        self.settings.sidebar_visible = !self.settings.sidebar_visible;
        if !self.settings.sidebar_visible {
            self.focus = Focus::Viewer;
        }
        self.settings.save();
        self.relayout();
    }

    /// Reads the explorer's folders again.
    pub(crate) fn refresh_explorer(&mut self) {
        // The library may have been created since.
        self.explorer.set_roots(explorer_roots(&self.settings));
        self.explorer.refresh();
        self.update_details();
        self.relayout();
    }

    /// Shows a temporary message in the status bar.
    pub(crate) fn set_notice(&mut self, text: String) {
        self.notice = Some(text);
        // SAFETY: `self.hwnd` is our window.
        unsafe {
            SetTimer(Some(self.hwnd), NOTICE_TIMER, NOTICE_MS, None);
        }
        self.invalidate();
    }

    /// Removes the status bar message.
    pub(crate) fn clear_notice(&mut self) {
        // SAFETY: `self.hwnd` is our window.
        unsafe {
            let _ = KillTimer(Some(self.hwnd), NOTICE_TIMER);
        }
        if self.notice.take().is_some() {
            self.invalidate();
        }
    }

    /// Requests a repaint.
    pub(crate) fn invalidate(&self) {
        // SAFETY: `self.hwnd` is our window.
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    /// Physical pixels per logical pixel.
    fn scale(&self) -> f32 {
        // SAFETY: `self.hwnd` is our window.
        unsafe { GetDpiForWindow(self.hwnd) }.max(96) as f32 / 96.0
    }

    /// Client area size, in logical pixels.
    pub(crate) fn logical_size(&self) -> (f32, f32) {
        let mut rc = RECT::default();
        // SAFETY: `self.hwnd` is our window and `rc` a local.
        unsafe {
            let _ = GetClientRect(self.hwnd, &raw mut rc);
        }
        let s = self.scale();
        let size = ((rc.right - rc.left) as f32 / s, (rc.bottom - rc.top) as f32 / s);
        // Minimised, the window measures nothing: what changes meanwhile is laid out for when it is back.
        if size.0 > 0.0 && size.1 > 0.0 {
            self.last_size.set(size);
        }
        self.last_size.get()
    }

    /// Size of the viewer, in logical pixels.
    pub(crate) fn viewer_size(&self) -> (f32, f32) {
        let v = self.shell.viewer;
        ((v.right - v.left).max(0.0), (v.bottom - v.top).max(0.0))
    }

    /// Pointer position relative to the viewer.
    pub(crate) fn viewer_mouse(&self) -> (f32, f32) {
        (self.mouse.0 - self.shell.viewer.left, self.mouse.1 - self.shell.viewer.top)
    }

    /// The pointer is over the viewer of an open document.
    fn in_viewer(&self) -> bool {
        self.doc().is_some() && !self.card_shown() && self.face().has_timeline() && contains(&self.shell.viewer, self.mouse.0, self.mouse.1)
    }

    /// The tab whose document is seen; none while a card is in its place.
    pub(super) fn shown_tab(&self) -> usize {
        if self.card_shown() { usize::MAX } else { self.active }
    }

    /// Tabs of the open documents, for the shell.
    fn tabs(&self) -> Vec<shell::Tab> {
        self.docs
            .iter()
            .map(|d| shell::Tab { title: d.tab_title(), kind: d.kind, has_map: scene::has_map(d), face: d.map_state.face })
            .collect()
    }

    /// Recomputes the positions of everything after a change of document,
    /// filters, zoom, size or panels.
    pub(crate) fn relayout(&mut self) {
        let (w, h) = self.logical_size();
        let tabs = self.tabs();
        let input = shell::Input {
            sidebar: self.settings.sidebar_visible.then_some(self.settings.sidebar_w),
            panel: self.settings.panel,
            details: self.details.is_some(),
            tabs: &tabs,
            active_tab: self.shown_tab(),
            card: self.card_shown(),
            recent: self.settings.recent.len(),
            editor: self.editor_shown() && !self.card_shown() && self.editor_beside_map(w),
            editor_w: self.settings.editor_w,
        };
        self.shell = shell::layout(&self.gfx, &input, w, h);
        self.numbers = self.doc().map_or_else(Vec::new, |d| self.options.numbers(&d.bo));
        self.rebuild_scene();
        self.layout_dialog();
        self.layout_editor();
        self.layout_maps();
        self.layout_players();
        let tree_h = self.shell.tree.bottom - self.shell.tree.top;
        self.explorer.clamp_scroll(tree_h);
        self.library.clamp_scroll(tree_h);

        let (vw, vh) = self.viewer_size();
        let doc = self.docs.get(self.active).map(|d| &d.bo);
        self.layout = doc.map_or_else(Layout::empty, |d| {
            let card_w = view::card_width(&self.gfx, d, &self.options);
            layout::build(d, &self.options, vw, view::body_height(vh), card_w)
        });
        self.counts = doc.map_or_else(Vec::new, |d| self.options.counts(d));
        self.buttons = view::toolbar(&self.gfx, doc, &self.options, vw, self.file_info());
        // Card texts near the view are laid out now; the rest after the next frame.
        if let Some(d) = doc {
            let len = view::viewport_len(&self.layout, vw, vh);
            view::prewarm(&self.gfx, d, &self.layout, Some((self.scroll - len, self.scroll + len * 2.0)));
            self.prewarm_pending = true;
        }
        let max = self.max_scroll();
        self.scroll = self.scroll.clamp(0.0, max);
        self.scroll_target = self.scroll_target.clamp(0.0, max);
        self.update_hover();
        self.invalidate();
    }

    /// What the viewer header shows of the active file.
    pub(crate) fn file_info(&self) -> view::FileInfo {
        self.docs.get(self.active).map_or_else(view::FileInfo::default, |d| view::FileInfo {
            is_bo: d.file.is_some(),
            sides: d.file.as_ref().map_or(0, buildorder::bo::BoFile::sides),
            dirty: d.dirty,
            variation: d.variation.is_some(),
        })
    }

    /// Badges of the variations that start on the lines the viewer shows: the
    /// main line's in its column and, with a variation open, the variation's
    /// own variations in the second column.
    pub(crate) fn branches(&self) -> Vec<view::Branch> {
        let Some(d) = self.docs.get(self.active) else { return Vec::new() };
        let Some(f) = &d.file else { return Vec::new() };
        let mut out = Vec::new();
        let mut add = |line: Option<&str>, player: usize| {
            for v in f.branches_of(line) {
                let steps = f.line(Some(&v.id));
                let start = v.from.saturating_sub(1);
                let n = v.number().parse::<usize>().unwrap_or(1);
                let (when, what) = v.trigger_parts();
                out.push(view::Branch {
                    id: v.id.clone(),
                    number: v.id.clone(),
                    player,
                    event: start,
                    color: theme::BRANCH_COLORS[(n.saturating_sub(1)) % theme::BRANCH_COLORS.len()],
                    title: v.name.clone(),
                    seen: [when, what].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" · "),
                    steps: steps
                        .iter()
                        .skip(start)
                        .take(6)
                        .map(|s| {
                            format!(
                                "{}   {}   {}",
                                buildorder::bo::clock(s.frame),
                                buildorder::bo::supply_text(s.supply_x2, s.cap_x2),
                                buildorder::bo::item_name(s.item, s.level)
                            )
                        })
                        .collect(),
                    total: v.steps.len(),
                });
            }
        };
        match &d.variation {
            None => add(None, 0),
            Some(id) => add(Some(id), 1),
        }
        out
    }

    /// Opens a variation next to the main line, or closes it (`None`).
    pub(crate) fn show_variation(&mut self, id: Option<String>) {
        if let Some(d) = self.docs.get_mut(self.active) {
            self.editor.end();
            d.variation = id;
            d.side = 0;
            d.selected = None;
        }
        self.refresh_doc();
        // A variation shows both its columns; the main line's reference
        // starts hidden again.
        self.options.visible = [true; 8];
        if let Some(d) = self.docs.get(self.active)
            && d.variation.is_none()
            && d.bo.players.get(1).is_some_and(|p| p.reference)
        {
            self.options.visible[1] = false;
        }
        self.relayout();
    }

    /// Largest scroll offset.
    pub(crate) fn max_scroll(&self) -> f32 {
        let (w, h) = self.viewer_size();
        (self.layout.length - view::viewport_len(&self.layout, w, h)).max(0.0)
    }

    /// Scrolls with an animation (wheel, keyboard) or at once (thumb drag).
    pub(crate) fn scroll_to(&mut self, target: f32, animate: bool) {
        let target = target.clamp(0.0, self.max_scroll());
        if animate {
            if self.scroll.total_cmp(&self.scroll_target).is_eq() {
                // Starting a new animation: pretend one frame has passed.
                let now = Instant::now();
                self.last_tick = now.checked_sub(Duration::from_millis(16)).unwrap_or(now);
            }
            self.scroll_target = target;
        } else {
            self.scroll = target;
            self.scroll_target = target;
            self.update_hover();
        }
        self.invalidate();
    }

    /// Scrolls by `delta` logical pixels from the current animation target.
    pub(crate) fn scroll_by(&mut self, delta: f32) {
        self.scroll_to(self.scroll_target + delta, true);
    }

    /// Recomputes what is under the pointer and repaints if it changed.
    pub(crate) fn update_hover(&mut self) {
        // The editor's divider comes first: it lies over the edge of both panes.
        let on_editor_splitter = self.drag.is_none()
            && self
                .shell
                .editor_splitter
                .is_some_and(|s| self.mouse.0 >= s.left && self.mouse.0 <= s.right && self.mouse.1 >= s.top && self.mouse.1 <= s.bottom);
        let editor_hover = if on_editor_splitter {
            None
        } else if self.shell.editor.is_some() {
            editor::hit(&self.editor_rects, self.mouse.0, self.mouse.1)
        } else {
            None
        };
        if editor_hover != self.editor_hover {
            self.editor_hover = editor_hover;
            self.invalidate();
        }
        let map_hover = if on_editor_splitter || editor_hover.is_some() { None } else { self.map_hit() };
        if map_hover != self.map_hover {
            self.map_hover = map_hover;
            self.invalidate();
        }
        let maps_hover = self.maps_hit();
        if maps_hover != self.maps_hover {
            self.maps_hover = maps_hover;
            self.invalidate();
        }
        let players_hover = self.players_hit();
        if players_hover != self.players_hover {
            self.players_hover = players_hover;
            self.invalidate();
        }
        let (hover, shell_hover) = if on_editor_splitter {
            (Hover::None, Some(Hit::EditorSplitter))
        } else if editor_hover.is_some() || map_hover.is_some() || maps_hover.is_some() || players_hover.is_some() {
            (Hover::None, None)
        } else if self.in_viewer() {
            let (w, h) = self.viewer_size();
            let (x, y) = self.viewer_mouse();
            let on_button = self.buttons.iter().position(|b| x >= b.r.left && x <= b.r.right && y >= b.r.top && y <= b.r.bottom);
            let on_scrollbar = view::on_scrollbar(&self.layout, x, y, w, h) && self.max_scroll() > 0.0;
            let hover = if let Some(i) = on_button {
                Hover::Button(i)
            } else if on_scrollbar {
                Hover::Scrollbar
            } else if let Some(i) = view::branch_at(&self.layout, self.scroll, &self.branches(), x, y) {
                Hover::Branch(i)
            } else if let Some(i) = view::card_at(&self.layout, self.scroll, x, y, h) {
                Hover::Card(i)
            } else {
                Hover::None
            };
            (hover, None)
        } else {
            let (rows, scroll) = self.list_metrics();
            (Hover::None, shell::hit(&self.shell, rows, scroll, self.mouse.0, self.mouse.1))
        };
        if hover != self.hover || shell_hover != self.shell_hover {
            self.hover = hover;
            self.shell_hover = shell_hover;
            self.invalidate();
        }
    }

    /// Changes the zoom, keeping the moment under `anchor` (a viewer
    /// coordinate along the timeline) or the centre of the view in place.
    pub(crate) fn set_zoom(&mut self, zoom: f32, anchor: Option<f32>) {
        let zoom = zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        if (zoom - self.options.zoom).abs() < 1e-4 {
            return;
        }
        let (w, h) = self.viewer_size();
        let l = &self.layout;
        let origin = view::view_origin(l);
        let a = anchor.unwrap_or(origin + view::viewport_len(l, w, h) / 2.0) - origin;
        let frame = l.frame_at(a + self.scroll);
        self.options.zoom = zoom;
        self.relayout();
        if let Some(t) = frame.and_then(|f| self.layout.t_of_frame(f)) {
            self.scroll_to(t - a, false);
        }
    }

    /// The viewer's area, in logical window pixels.
    pub(crate) fn viewer_rect(&self) -> D2D_RECT_F {
        rect(self.shell.viewer.left, self.shell.viewer.top, self.shell.viewer.right, self.shell.viewer.bottom)
    }
}

/// Header of a build order in the viewer: title · length · matchup.
pub(crate) fn bo_heading(f: &BoFile, bo: &BuildOrder, file_name: &str) -> String {
    let stem = file_name.strip_suffix(".bo").unwrap_or(file_name);
    let title = if !f.title.is_empty() {
        &f.title
    } else if !f.player.is_empty() {
        &f.player
    } else {
        stem
    };
    let head = format!("{title}   ·   {}   ·   {}", view::clock(bo.header.frames), matchup_of(f, bo.players[0].player.race));
    match credit_line(f) {
        Some(c) => format!("{head}   ·   {c}"),
        None => head,
    }
}

/// Who a build order is by, for its header: the author and the contributor
/// who improved it most (most credits; the latest on a tie). Without credits,
/// where it comes from when that is a replay.
pub(crate) fn credit_line(f: &BoFile) -> Option<String> {
    let t = s::tr();
    let people = f.contributors();
    let Some(author) = people.first() else {
        return match f.origin {
            buildorder::bo::Origin::Replay => Some(t.badge_replay.to_owned()),
            buildorder::bo::Origin::Edited => Some(t.badge_edited.to_owned()),
            buildorder::bo::Origin::Scratch => None,
        };
    };
    let mut line = crate::i18n::fill(t.bo_by, &[&author.name]);
    let mut best: Option<(&str, usize)> = None;
    for c in people.iter().skip(1).filter(|c| c.name != author.name) {
        let n = people.iter().filter(|o| o.name == c.name).count();
        if best.is_none_or(|(_, m)| n >= m) {
            best = Some((&c.name, n));
        }
    }
    if let Some((name, _)) = best {
        line.push_str(" · ");
        line.push_str(&crate::i18n::fill(t.bo_improved, &[&name]));
    }
    Some(line)
}

/// Roots of the explorer: the replays folder, and the library once it exists.
pub(crate) fn explorer_roots(st: &Settings) -> Vec<PathBuf> {
    let mut roots = vec![st.replays_dir()];
    let lib = settings::library_dir();
    if lib.is_dir() && !roots.iter().any(|r| settings::same_path(r, &lib)) {
        roots.push(lib);
    }
    roots
}

/// Matchup of a build order: the one written, or the player's race alone.
fn matchup_of(f: &BoFile, race: replay::header::Race) -> String {
    if f.matchup.is_empty() { race.letter().to_string() } else { f.matchup.clone() }
}

/// An answer to the unsaved-changes question.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Answer {
    Yes,
    No,
    Cancel,
}
