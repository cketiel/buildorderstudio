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

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use replay::build_order::BuildOrder;
use windows::Win32::Foundation::{D2DERR_RECREATE_TARGET, HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Dxgi::{DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET};
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, KillTimer, PostMessageW, SetTimer, SetWindowTextW, WM_CLOSE};
use windows::core::HSTRING;

use crate::document::editing::Snapshot;
use crate::i18n::{self, Lang};
use crate::platform::gfx::{self, Gfx, rect};
use crate::services::library::Library;
use crate::settings::{self, Panel, Settings};
use crate::strings as s;
use crate::ui::editor::{self, Editor};
use crate::ui::explorer::{self, Explorer, Kind};
use crate::ui::layout::{self, Layout, Options, Orientation, ViewMode};
use crate::ui::menu::{self, Command, Menu};
use crate::ui::shell::{self, DetailButton, Details, Hit, SideButton, StartItem};
use crate::ui::theme;
use crate::ui::view::{self, Action, Button, Filter, Hover};
use buildorder::bo::{self, BoFile};

pub const ZOOM_MIN: f32 = 0.25;
pub const ZOOM_MAX: f32 = 8.0;
/// Zoom factor of one wheel notch or key press.
pub const ZOOM_STEP: f32 = 1.25;
/// Scroll distance of one arrow key press, in logical pixels.
const ARROW_STEP: f32 = 80.0;
/// Speed of the scroll animation (exponential smoothing rate, per second).
const SCROLL_SMOOTHING: f32 = 18.0;
/// The first frames load fonts and glyphs, so their timing is not shown.
const WARMUP_FRAMES: u32 = 3;
/// Timer that clears the status bar notice.
pub const NOTICE_TIMER: usize = 1;
/// How long a notice stays in the status bar, in milliseconds.
const NOTICE_MS: u32 = 4000;

/// Something the window must do once the application state is released,
/// because it runs its own message loop (menus, dialogs, message boxes).
pub enum Deferred {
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
pub struct Doc {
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
}

impl Doc {
    pub fn new(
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
        }
    }

    /// Name on the tab: the file's, with a dot while there are unsaved changes.
    pub fn tab_title(&self) -> String {
        if self.dirty { format!("{} \u{25cf}", self.file_name) } else { self.file_name.clone() }
    }
}

/// What has the keyboard.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Tree,
    Viewer,
}

/// A drag in progress.
#[derive(Clone, Copy)]
pub enum Drag {
    /// The viewer's scroll bar thumb: initial pointer position along the
    /// timeline and initial scroll offset.
    Thumb(f32, f32),
    /// The tree's scroll bar thumb: initial pointer y and scroll offset.
    TreeThumb(f32, f32),
    /// The editor panel's scroll bar thumb: initial pointer y and scroll offset.
    EditorThumb(f32, f32),
    /// The splitter: initial pointer x and side bar width.
    Splitter(f32, f32),
    /// The editor's splitter: initial pointer x and editor width.
    EditorSplitter(f32, f32),
    /// A step of a build order (its event), from a pointer position along the
    /// timeline; it moves once the pointer has gone a few pixels.
    Step(usize, f32),
}

pub struct App {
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
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Installs the application state for the current thread.
pub fn install(app: App) {
    APP.with(|cell| *cell.borrow_mut() = Some(app));
}

/// Runs `f` on the application state.
///
/// Returns `None` if the state does not exist yet or is already borrowed (a
/// re-entrant message, such as one Windows sends from inside another handler).
pub fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(f))
}

fn contains(r: &D2D_RECT_F, x: f32, y: f32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

/// Opens a web address in the default browser.
pub fn open_url(url: &str) {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    unsafe {
        ShellExecuteW(None, windows::core::w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL);
    }
}

/// Shows a folder in Windows Explorer.
fn open_in_explorer(dir: &Path) {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    unsafe {
        ShellExecuteW(None, windows::core::w!("open"), &HSTRING::from(dir.as_os_str()), None, None, SW_SHOWNORMAL);
    }
}

/// Opens a text file in the program Windows has for its extension, or in
/// Notepad when there is none (instead of the "Open with" dialog).
pub fn open_in_editor(path: &Path) {
    use windows::Win32::UI::Shell::{ASSOCF_NONE, ASSOCSTR_EXECUTABLE, AssocQueryStringW, ShellExecuteW};
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::PWSTR;
    let ext = HSTRING::from(format!(".{}", path.extension().unwrap_or_default().to_string_lossy()));
    let mut buf = [0u16; 512];
    let mut len = buf.len() as u32;
    let associated =
        unsafe { AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_EXECUTABLE, &ext, None, Some(PWSTR(buf.as_mut_ptr())), &mut len) }.is_ok();
    let file = HSTRING::from(path.as_os_str());
    unsafe {
        if associated {
            ShellExecuteW(None, windows::core::w!("open"), &file, None, None, SW_SHOWNORMAL);
        } else {
            let args = HSTRING::from(format!("\"{}\"", path.display()));
            ShellExecuteW(None, windows::core::w!("open"), windows::core::w!("notepad.exe"), &args, None, SW_SHOWNORMAL);
        }
    }
}

/// Opens a file in another instance of the application.
fn open_in_new_window(path: &Path) {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    // ShellExecute instead of std::process::Command, which would add tens
    // of kilobytes to the executable for a single call.
    if let Ok(exe) = std::env::current_exe() {
        let args = HSTRING::from(format!("\"{}\"", path.display()));
        unsafe {
            ShellExecuteW(None, windows::core::w!("open"), &HSTRING::from(exe.as_os_str()), &args, None, SW_SHOWNORMAL);
        }
    }
}

impl App {
    /// Creates the state for a window with nothing open yet.
    pub fn new(hwnd: HWND, gfx: Gfx, started: Instant, settings: Settings) -> Self {
        let explorer = Explorer::new(explorer_roots(&settings));
        let mut library = Library::new();
        if let Some(p) = settings.study.clone()
            && library.open_study(&p).is_err()
        {
            library.close_study();
        }
        library.rebuild(settings.panel);
        Self {
            hwnd,
            gfx,
            docs: Vec::new(),
            active: 0,
            error: None,
            options: Options::default(),
            layout: Layout::empty(),
            buttons: Vec::new(),
            counts: Vec::new(),
            shell: shell::Rects::default(),
            settings,
            explorer,
            details: None,
            scroll: 0.0,
            scroll_target: 0.0,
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
        }
    }

    /// The active document.
    pub fn doc(&self) -> Option<&Doc> {
        self.docs.get(self.active)
    }

    /// Opens a file from disk in a new tab (or shows its tab if it is already
    /// open), or reports the error.
    pub fn open(&mut self, path: &str) {
        // Absolute, so the recent files list and the tabs work from anywhere.
        let path = std::path::absolute(path).unwrap_or_else(|_| PathBuf::from(path));
        if let Some(i) = self.docs.iter().position(|d| settings::same_path(&d.path, &path)) {
            self.activate(i);
            return;
        }
        let file_name = path.file_name().map_or(path.display().to_string(), |n| n.to_string_lossy().into_owned());
        let kind = Kind::of_file(&path).unwrap_or(Kind::Replay);
        if kind == Kind::Study {
            self.open_study(&path);
            return;
        }
        // Only parsing is timed; the disk read depends on the system cache.
        let mut elapsed = 0.0;
        let result = std::fs::read(&path).map_err(|e| s::read_error(&e)).and_then(|bytes| {
            let t = Instant::now();
            let r = if kind == Kind::BuildOrder {
                read_bo(&bytes).map(|f| (f.to_build_order(), Some(f)))
            } else {
                replay::parse(&bytes).map(|bo| (bo, None)).map_err(|e| s::parse_error(&e))
            };
            elapsed = t.elapsed().as_secs_f64() * 1000.0;
            r
        });
        match result {
            Ok((bo, file)) => {
                self.parse_ms = Some(elapsed);
                self.error = None;
                self.settings.add_recent(&path);
                self.settings.save();
                let location = path.parent().map_or(String::new(), |p| p.display().to_string());
                let ordinals = layout::ordinals(&bo);
                self.save_view_state();
                self.commit_field();
                self.docs.push(Doc::new(kind, bo, file, path.clone(), file_name, location, ordinals));
                self.active = self.docs.len() - 1;
                // The build order the main line is played against comes from
                // the database; it is there, hidden until its player is shown.
                self.refresh_doc();
                if let Some(d) = self.docs.last_mut()
                    && d.bo.players.get(1).is_some_and(|p| p.reference)
                {
                    d.visible[1] = false;
                }
                self.load_view_state();
                self.focus = Focus::Viewer;
                if self.explorer.reveal(&path) {
                    self.update_details();
                }
            }
            Err(e) => {
                let msg = s::file_error(&file_name, &e);
                if self.docs.is_empty() {
                    self.error = Some(msg);
                } else {
                    self.set_notice(msg);
                }
            }
        }
        self.relayout();
    }

    /// Keeps the active tab's scroll and visible players while another one shows.
    pub fn save_view_state(&mut self) {
        let (scroll, visible) = (self.scroll_target, self.options.visible);
        if let Some(d) = self.docs.get_mut(self.active) {
            d.scroll = scroll;
            d.visible = visible;
        }
    }

    /// Brings back the active tab's scroll and visible players.
    pub fn load_view_state(&mut self) {
        let (scroll, visible) = self.doc().map_or((0.0, [true; 8]), |d| (d.scroll, d.visible));
        self.scroll = scroll;
        self.scroll_target = scroll;
        self.options.visible = visible;
        self.frames = 0;
        self.editor.end();
        self.editor.scroll = 0.0;
        self.set_title();
    }

    /// Window title: the active document's name.
    pub fn set_title(&self) {
        let title = self.doc().map_or(s::APP_NAME.to_owned(), |d| s::window_title(&d.tab_title()));
        unsafe {
            let _ = SetWindowTextW(self.hwnd, &HSTRING::from(title));
        }
    }

    /// Shows a tab.
    pub fn activate(&mut self, i: usize) {
        if i >= self.docs.len() || i == self.active {
            return;
        }
        self.commit_field();
        self.save_view_state();
        self.active = i;
        self.load_view_state();
        self.focus = Focus::Viewer;
        self.relayout();
    }

    /// Closes a tab.
    pub fn close_tab(&mut self, i: usize) {
        if i >= self.docs.len() {
            return;
        }
        if i != self.active {
            self.docs.remove(i);
            if i < self.active {
                self.active -= 1;
            }
            self.relayout();
            return;
        }
        self.docs.remove(i);
        // The tab to the left takes its place.
        self.active = i.saturating_sub(1).min(self.docs.len().saturating_sub(1));
        self.load_view_state();
        if self.docs.is_empty() {
            self.focus = Focus::Tree;
        }
        self.relayout();
    }

    /// Closes the active tab.
    pub fn close(&mut self) {
        self.close_tab(self.active);
    }

    /// Changes the interface language and remembers it.
    pub fn set_language(&mut self, lang: Lang) {
        i18n::set(lang);
        self.settings.lang = Some(lang);
        self.settings.save();
        self.gfx.reload_fonts();
        self.notice = None;
        self.update_details();
        self.relayout();
    }

    /// Makes the explorer show another folder and remembers it.
    pub fn set_folder(&mut self, path: PathBuf) {
        self.settings.replays_dir = if settings::same_path(&path, &settings::default_replays_dir()) { None } else { Some(path.clone()) };
        self.settings.save();
        self.explorer = Explorer::new(explorer_roots(&self.settings));
        self.details = None;
        self.show_panel(Panel::Explorer);
    }

    /// Shows a panel of the side bar.
    pub fn show_panel(&mut self, p: Panel) {
        let changed = self.settings.panel != p;
        self.settings.sidebar_visible = true;
        self.settings.panel = p;
        self.settings.save();
        if changed {
            self.library.selected = None;
            self.library.scroll = 0.0;
            self.search_focused = false;
        }
        self.relayout();
        self.rebuild_list();
        self.update_details();
        self.relayout();
    }

    /// Shows or hides the side bar.
    pub fn toggle_sidebar(&mut self) {
        self.settings.sidebar_visible = !self.settings.sidebar_visible;
        if !self.settings.sidebar_visible {
            self.focus = Focus::Viewer;
        }
        self.settings.save();
        self.relayout();
    }

    /// Reads the explorer's folders again.
    pub fn refresh_explorer(&mut self) {
        // The library may have been created since.
        self.explorer.set_roots(explorer_roots(&self.settings));
        self.explorer.refresh();
        self.update_details();
        self.relayout();
    }

    /// Recomputes the details of the file selected in the side bar.
    pub fn update_details(&mut self) {
        if self.settings.panel != Panel::Explorer {
            self.details = self.list_details();
            return;
        }
        self.details = self.explorer.selection().and_then(|n| {
            let name = n.name.clone();
            match n.kind {
                Kind::Folder => Some(Details::Folder { name, count: self.explorer.selected.map_or(0, |i| self.explorer.child_count(i)) }),
                k => self.file_details(&n.path.clone(), k, name),
            }
        });
    }

    /// Details of a replay, build order or study file.
    pub fn file_details(&self, path: &Path, kind: Kind, name: String) -> Option<Details> {
        Some(match kind {
            Kind::Folder => return None,
            Kind::Study => {
                let is_zip = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("bosz"));
                let lines = if is_zip {
                    vec![s::tr().study_package.to_owned()]
                } else {
                    match std::fs::read_to_string(path)
                        .map_err(|e| s::read_error(&e))
                        .and_then(|t| buildorder::study::Study::parse(&t).map_err(|e| s::study_error(&e)))
                    {
                        Ok(st) => {
                            let n = st.entries().count();
                            let mut l = vec![s::study_summary(
                                st.race.map_or("", shell::race_name),
                                n,
                                st.folders.iter().filter(|f| !f.path.is_empty()).count(),
                            )];
                            if !st.notes.is_empty() {
                                l.push(st.notes.lines().next().unwrap_or("").to_owned());
                            }
                            l
                        }
                        Err(message) => return Some(Details::Error { name, message }),
                    }
                };
                Details::Study { name, lines }
            }
            Kind::BuildOrder => match std::fs::read(path).map_err(|e| s::read_error(&e)).and_then(|b| read_bo(&b)) {
                Ok(f) => {
                    let bo = f.to_build_order();
                    let race = bo.players[0].player.race;
                    let length = view::clock(bo.header.frames);
                    Details::File {
                        kind: Kind::BuildOrder,
                        name,
                        map: if f.title.is_empty() { f.map.clone() } else { f.title.clone() },
                        summary: format!("{}{}{}", s::replay_summary(&matchup_of(&f, race), &length), s::SEP, s::bo_steps(f.steps.len())),
                        date: if f.title.is_empty() { String::new() } else { f.map.clone() },
                        players: vec![(bo.players[0].player.name.clone(), race, view::pcolor(&bo, 0))],
                    }
                }
                Err(message) => Details::Error { name, message },
            },
            Kind::Replay => {
                match std::fs::read(path).map_err(|e| s::read_error(&e)).and_then(|b| replay::parse(&b).map_err(|e| s::parse_error(&e))) {
                    Ok(bo) => {
                        let matchup = bo.players.iter().map(|p| p.player.race.letter().to_string()).collect::<Vec<_>>().join("v");
                        Details::File {
                            kind: Kind::Replay,
                            name,
                            map: bo.header.map_name.clone(),
                            summary: s::replay_summary(&matchup, &view::clock(bo.header.frames)),
                            date: s::local_date(bo.header.start_time as u64),
                            players: (0..bo.players.len())
                                .map(|i| (bo.players[i].player.name.clone(), bo.players[i].player.race, view::pcolor(&bo, i)))
                                .collect(),
                        }
                    }
                    Err(message) => Details::Error { name, message },
                }
            }
        })
    }

    /// Folder and file name the Save dialog suggests for the build order of a
    /// player of the active document: the build order's own file, or a new
    /// one in the library.
    pub fn save_suggestion(&self, player: usize) -> Option<(PathBuf, String)> {
        let d = self.doc()?;
        if d.kind == Kind::BuildOrder && d.path.as_os_str().is_empty() {
            return Some(Self::untitled_suggestion(d));
        }
        if d.kind == Kind::BuildOrder && crate::services::library::in_official(&d.path) {
            // The official database is never written to: a copy goes to the library.
            return Some((settings::build_orders_dir(), d.file_name.clone()));
        }
        if d.kind == Kind::BuildOrder {
            return Some((d.path.parent()?.to_path_buf(), d.file_name.clone()));
        }
        let p = &d.bo.players.get(player)?.player;
        Some((settings::build_orders_dir(), bo::file_name(&bo::default_name(&p.name, &d.bo.header.map_name))))
    }

    /// Saves the build order of a player of the active document.
    pub fn save_bo(&mut self, player: usize, path: &Path) {
        let Some(d) = self.doc() else { return };
        let file = match &d.file {
            Some(f) => f.clone(),
            None if player < d.bo.players.len() => BoFile::from_replay(&d.bo, player, &d.file_name),
            None => return,
        };
        let name = path.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match std::fs::write(path, file.to_text()) {
            Ok(()) => {
                self.saved_as(path);
                self.settings.add_recent(path);
                self.settings.save();
                self.set_notice(s::saved(&name));
                // The library becomes a root of the explorer once it exists.
                self.explorer.set_roots(explorer_roots(&self.settings));
                if self.explorer.reveal(path) {
                    let view_h = self.shell.tree.bottom - self.shell.tree.top;
                    if let Some(r) = self.explorer.selected.and_then(|n| self.explorer.row_of(n)) {
                        self.explorer.ensure_visible(r, view_h);
                    }
                }
                self.update_details();
            }
            Err(e) => self.set_notice(s::save_error(&name, &e)),
        }
        self.relayout();
    }

    /// Shows a temporary message in the status bar.
    pub fn set_notice(&mut self, text: String) {
        self.notice = Some(text);
        unsafe {
            SetTimer(Some(self.hwnd), NOTICE_TIMER, NOTICE_MS, None);
        }
        self.invalidate();
    }

    /// Removes the status bar message.
    pub fn clear_notice(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), NOTICE_TIMER);
        }
        if self.notice.take().is_some() {
            self.invalidate();
        }
    }

    /// Requests a repaint.
    pub fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    /// Physical pixels per logical pixel.
    fn scale(&self) -> f32 {
        unsafe { GetDpiForWindow(self.hwnd) }.max(96) as f32 / 96.0
    }

    /// Client area size, in logical pixels.
    pub fn logical_size(&self) -> (f32, f32) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
        }
        let s = self.scale();
        ((rc.right - rc.left) as f32 / s, (rc.bottom - rc.top) as f32 / s)
    }

    /// Size of the viewer, in logical pixels.
    pub fn viewer_size(&self) -> (f32, f32) {
        let v = self.shell.viewer;
        ((v.right - v.left).max(0.0), (v.bottom - v.top).max(0.0))
    }

    /// Pointer position relative to the viewer.
    pub fn viewer_mouse(&self) -> (f32, f32) {
        (self.mouse.0 - self.shell.viewer.left, self.mouse.1 - self.shell.viewer.top)
    }

    /// The pointer is over the viewer of an open document.
    fn in_viewer(&self) -> bool {
        self.doc().is_some() && contains(&self.shell.viewer, self.mouse.0, self.mouse.1)
    }

    /// Tabs of the open documents, for the shell.
    fn tabs(&self) -> Vec<shell::Tab> {
        self.docs.iter().map(|d| shell::Tab { title: d.tab_title(), kind: d.kind }).collect()
    }

    /// Recomputes the positions of everything after a change of document,
    /// filters, zoom, size or panels.
    pub fn relayout(&mut self) {
        let (w, h) = self.logical_size();
        let tabs = self.tabs();
        let input = shell::Input {
            sidebar: self.settings.sidebar_visible.then_some(self.settings.sidebar_w),
            panel: self.settings.panel,
            details: self.details.is_some(),
            tabs: &tabs,
            recent: self.settings.recent.len(),
            editor: self.editor_shown(),
            editor_w: self.settings.editor_w,
        };
        self.shell = shell::layout(&self.gfx, &input, w, h);
        self.layout_dialog();
        self.layout_editor();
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
    pub fn file_info(&self) -> view::FileInfo {
        self.docs.get(self.active).map_or_else(view::FileInfo::default, |d| view::FileInfo {
            is_bo: d.file.is_some(),
            sides: d.file.as_ref().map_or(0, |f| f.sides()),
            dirty: d.dirty,
            variation: d.variation.is_some(),
        })
    }

    /// Badges of the variations that start on the lines the viewer shows: the
    /// main line's in its column and, with a variation open, the variation's
    /// own variations in the second column.
    pub fn branches(&self) -> Vec<view::Branch> {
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
                    color: view::BRANCH_COLORS[(n.saturating_sub(1)) % view::BRANCH_COLORS.len()],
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
    pub fn show_variation(&mut self, id: Option<String>) {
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
    pub fn max_scroll(&self) -> f32 {
        let (w, h) = self.viewer_size();
        (self.layout.length - view::viewport_len(&self.layout, w, h)).max(0.0)
    }

    /// Scrolls with an animation (wheel, keyboard) or at once (thumb drag).
    pub fn scroll_to(&mut self, target: f32, animate: bool) {
        let target = target.clamp(0.0, self.max_scroll());
        if animate {
            if self.scroll == self.scroll_target {
                // Starting a new animation: pretend one frame has passed.
                self.last_tick = Instant::now() - Duration::from_millis(16);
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
    pub fn scroll_by(&mut self, delta: f32) {
        self.scroll_to(self.scroll_target + delta, true);
    }

    /// Recomputes what is under the pointer and repaints if it changed.
    pub fn update_hover(&mut self) {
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
        let (hover, shell_hover) = if on_editor_splitter {
            (Hover::None, Some(Hit::EditorSplitter))
        } else if editor_hover.is_some() {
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
    pub fn set_zoom(&mut self, zoom: f32, anchor: Option<f32>) {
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

    /// Runs a toolbar action. `solo` (Ctrl held) keeps only the chosen filter
    /// or player.
    pub fn apply(&mut self, a: Action, solo: bool) {
        let o = &mut self.options;
        match a {
            Action::View(m) => o.mode = m,
            // The orientation belongs to the common view, so choosing one shows it.
            Action::Orientation(or) => {
                let changed = o.orientation != or;
                o.orientation = or;
                o.mode = ViewMode::Common;
                if changed {
                    // Positions along the timeline do not carry over to the other direction.
                    self.scroll = 0.0;
                    self.scroll_target = 0.0;
                }
            }
            Action::Durations => o.durations = !o.durations,
            Action::Menu(_)
            | Action::Save
            | Action::SaveAs
            | Action::Print
            | Action::TimeLimit
            | Action::AddOpponent
            | Action::CloseVariation => return,
            Action::Toggle(f) if solo && f != Filter::Cancelled && f != Filter::Failed => {
                o.workers = f == Filter::Workers;
                o.units = f == Filter::Units;
                o.buildings = f == Filter::Buildings;
                o.research = f == Filter::Research;
            }
            Action::Toggle(Filter::Workers) => o.workers = !o.workers,
            Action::Toggle(Filter::Units) => o.units = !o.units,
            Action::Toggle(Filter::Buildings) => o.buildings = !o.buildings,
            Action::Toggle(Filter::Research) => o.research = !o.research,
            Action::Toggle(Filter::Cancelled) => o.cancelled = !o.cancelled,
            Action::Toggle(Filter::Failed) => o.failed = !o.failed,
            Action::ZoomIn => return self.set_zoom(self.options.zoom * ZOOM_STEP, None),
            Action::ZoomOut => return self.set_zoom(self.options.zoom / ZOOM_STEP, None),
            Action::ZoomReset => return self.set_zoom(1.0, None),
            Action::Player(i) => {
                let n = self.docs.get(self.active).map_or(0, |d| d.bo.players.len().min(8));
                if i < n {
                    if solo {
                        o.visible = [false; 8];
                        o.visible[i] = true;
                    } else {
                        // At least one player always stays visible.
                        let others = (0..n).filter(|&j| j != i && o.visible[j]).count();
                        if !o.visible[i] || others > 0 {
                            o.visible[i] = !o.visible[i];
                        }
                    }
                }
            }
        }
        self.relayout();
    }

    /// Runs a command from a menu or a shortcut.
    pub fn command(&mut self, c: Command) -> Option<Deferred> {
        if c.is_planned() {
            self.set_notice(s::not_available(&menu::plain(&c.text())));
            return None;
        }
        match c {
            Command::Open => return Some(Deferred::OpenDialog),
            Command::StudyNew => return Some(Deferred::Menu(Menu::StudyRace)),
            Command::StudyNewFor(r) => return Some(Deferred::StudyNewDialog(r)),
            Command::StudyOpen => return Some(Deferred::StudyOpenDialog),
            Command::StudySave => match self.library.save_study() {
                Ok(()) if self.library.study.is_some() => {
                    let name = self.study_suggestion().1;
                    self.set_notice(s::saved(&format!("{name}.bos")));
                }
                Ok(()) => self.set_notice(s::tr().study_none_open.into()),
                Err(e) => self.set_notice(e),
            },
            Command::StudySaveAs | Command::StudyExport if self.library.study.is_none() => self.set_notice(s::tr().study_none_open.into()),
            Command::StudySaveAs => return Some(Deferred::StudySaveAsDialog),
            Command::StudyExport => return Some(Deferred::StudyExportDialog),
            Command::StudyAdd => return self.study_add(),
            Command::StudyClose => self.close_study(),
            Command::ShowStudy => self.show_panel(Panel::Study),
            Command::ShowDatabase => self.show_panel(Panel::Database),
            Command::DbDownload => self.db_download(),
            Command::DbAddMine => self.db_add_mine(),
            Command::DbAddToStudy => self.db_add_to_study(),
            Command::DbSuggest => self.db_suggest(),
            Command::DbOpenFolder => {
                let dir = settings::my_database_dir();
                let _ = std::fs::create_dir_all(&dir);
                open_in_explorer(&dir);
            }
            Command::SaveAs => self.open_save_dialog(None),
            Command::SavePlayer(i) => return Some(Deferred::SaveDialog(i)),
            Command::Save => return self.save(),
            Command::New => self.open_players_dialog(false, None),
            Command::AddOpponent => self.open_players_dialog(true, None),
            Command::Retime => self.retime(),
            Command::VarAdd => self.variation_add(),
            Command::VarBranch => self.variation_branch(),
            Command::VarPromote => self.variation_promote(),
            Command::VarDelete => self.variation_delete(),
            Command::ProposalExport => {
                let inside = self.bo_doc().is_some_and(|d| buildorder::proposal::database_root(&d.path).is_some());
                if !inside {
                    self.set_notice(s::tr().proposal_save_first.to_owned());
                    return None;
                }
                return Some(Deferred::ProposalExportDialog);
            }
            Command::ProposalImport => return Some(Deferred::ProposalImportDialog),
            Command::MissingHelp => return Some(Deferred::MissingHelpDialog),
            Command::Identify => return Some(Deferred::IdentifyDialog),
            Command::SuggestCorrections => return Some(Deferred::SuggestDialog),
            Command::ProposeOfficial => return Some(Deferred::ProposeOfficial),
            Command::GitHubSignIn => return Some(Deferred::GitHubSignIn),
            Command::MyProposals => return Some(Deferred::MyProposals),
            Command::ProposeWithKey => return Some(Deferred::ProposeWithKey),
            Command::KeyForget => {
                crate::services::github::forget_secret(crate::services::keys::TARGET);
                self.set_notice(s::tr().key_forgotten.to_owned());
            }
            Command::GitHubSignOut => {
                crate::services::github::forget_token();
                self.set_notice(s::tr().github_signed_out.to_owned());
            }
            Command::EditHelp => self.edit_help(),
            Command::StudyAddExisting => {
                self.study_target = Some(self.study_folder_target());
                return Some(Deferred::StudyAddDialog);
            }
            Command::StudyAddNew => {
                let folder = self.study_folder_target();
                self.open_players_dialog(false, Some(folder));
            }
            Command::StudyAddReplay => {
                self.study_target = Some(self.study_folder_target());
                return Some(Deferred::StudyAddReplayDialog);
            }
            Command::NewBo(r) => self.new_bo(r),
            Command::Undo => self.undo(),
            Command::Redo => self.redo(),
            Command::DeleteStep => self.delete_step(),
            Command::Editor => {
                self.commit_field();
                self.settings.editor_visible = !self.settings.editor_visible;
                self.settings.save();
                self.relayout();
            }
            Command::ChangeFolder => return Some(Deferred::PickFolder),
            Command::Close => return self.request_close(self.active),
            Command::NewWindow => {
                if let Some(d) = self.doc() {
                    open_in_new_window(&d.path);
                }
            }
            Command::Explorer => self.toggle_sidebar(),
            Command::Refresh => {
                self.library.load_databases();
                self.refresh_explorer();
                self.after_list_change();
            }
            Command::Recent(i) => {
                if let Some(p) = self.settings.recent.get(i).cloned() {
                    self.open(&p.to_string_lossy());
                }
            }
            Command::Exit => unsafe {
                let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, Default::default(), Default::default());
            },
            Command::View(m) => self.apply(Action::View(m), false),
            Command::Orientation(o) => self.apply(Action::Orientation(o), false),
            Command::Toggle(f) => self.apply(Action::Toggle(f), false),
            Command::Durations => self.apply(Action::Durations, false),
            Command::Queues => {
                self.options.queues = !self.options.queues;
                self.invalidate();
            }
            Command::Scouting => {
                self.options.scouting = !self.options.scouting;
                self.invalidate();
            }
            Command::TimeLimit(i) => {
                self.options.time_limit = view::TIME_LIMITS[i];
                self.options.step_limit = 0;
                self.relayout();
            }
            Command::Range => self.open_range_dialog(false),
            Command::Print => self.open_range_dialog(true),
            Command::ZoomIn => self.apply(Action::ZoomIn, false),
            Command::ZoomOut => self.apply(Action::ZoomOut, false),
            Command::ZoomReset => self.apply(Action::ZoomReset, false),
            Command::Language(l) => self.set_language(l),
            Command::Shortcuts => self.show_dialog(crate::ui::dialog::Form::Shortcuts),
            Command::About => self.show_dialog(crate::ui::dialog::Form::About),
            _ => {}
        }
        None
    }

    /// What the menus need to show checks and disabled items.
    pub fn menu_state(&self) -> menu::State {
        menu::State {
            options: self.options,
            shown: self.layout.mode,
            has_doc: self.doc().is_some(),
            sidebar: self.settings.sidebar_visible,
            recent: self.settings.recent.clone(),
            can_undo: self.bo_doc().is_some_and(|d| !d.undo.is_empty()),
            can_redo: self.bo_doc().is_some_and(|d| !d.redo.is_empty()),
            has_step: self.bo_doc().is_some_and(|d| d.selected.is_some()),
            is_bo: self.bo_doc().is_some(),
            editor: self.settings.editor_visible,
            study: self.library.study.is_some(),
            two_players: self.bo_doc().and_then(|d| d.file.as_ref()).is_some_and(|f| f.sides() > 1),
            variation: self.bo_doc().is_some_and(|d| d.variation.is_some()),
            editable: !self.doc().is_some_and(crate::document::editing::locked),
        }
    }

    /// Bottom-left corner of the button that opens a menu (logical window pixels).
    pub fn menu_anchor(&self, m: Menu) -> (f32, f32) {
        // The player choice drops down from the File menu it belongs to.
        let m = match m {
            Menu::StudyRace => Menu::Study,
            Menu::StudyAdd => {
                if let Some((_, r)) = self.shell.side_buttons.iter().find(|(b, _)| *b == SideButton::StudyAdd) {
                    return (r.left, r.bottom + 2.0);
                }
                Menu::Study
            }
            m => m,
        };
        if let Some((_, r)) = self.shell.menu.iter().find(|(x, _)| *x == m) {
            return (r.left, r.bottom + 1.0);
        }
        let v = self.shell.viewer;
        self.buttons
            .iter()
            .find(|b| b.action == Action::Menu(m))
            .map_or((v.left + 8.0, v.top), |b| (v.left + b.r.left, v.top + b.r.bottom + 2.0))
    }

    /// Texts of the status bar: hints on the left, timings on the right.
    fn status(&self) -> (String, String) {
        let mut left = String::new();
        let mut right = Vec::new();
        if let Some(notice) = &self.notice {
            left += notice;
        } else if let Some(doc) = self.doc() {
            left += &s::element_count(self.layout.cards.len());
            left += s::SEP;
            if self.options.mode == ViewMode::Common && self.layout.mode == ViewMode::Separate {
                left += s::tr().hint_common_needs_two;
            } else if doc.bo.players.is_empty() {
                left += s::tr().hint_no_players;
            } else if !doc.bo.is_1v1() && doc.kind != Kind::BuildOrder {
                left += &s::hint_not_1v1(doc.bo.players.len());
            } else {
                left += s::tr().hint_controls;
            }
        } else {
            left += &self.explorer.root().display().to_string();
        }
        if self.doc().is_some() {
            if self.frames >= WARMUP_FRAMES {
                right.push(s::draw_time(self.frame_ms));
            }
            right.push(s::parse_time(self.parse_ms.unwrap_or(0.0)));
        }
        if let Some(ms) = self.startup_ms {
            right.push(s::startup_time(ms));
        }
        (left, right.join(s::SEP))
    }

    /// Draws one frame. `sync` = 1 waits for the monitor; 0 is for benchmarks.
    /// Returns `false` if nothing could be drawn.
    pub fn render(&mut self, sync: u32) -> bool {
        let (w, h) = self.logical_size();
        // Advance the scroll animation (exponential smoothing).
        let now = Instant::now();
        let dt = (now - self.last_tick).as_secs_f32().min(0.05);
        self.last_tick = now;
        let animating = (self.scroll_target - self.scroll).abs() > 0.5;
        if animating {
            self.scroll += (self.scroll_target - self.scroll) * (1.0 - (-dt * SCROLL_SMOOTHING).exp());
            self.update_hover();
        } else {
            self.scroll = self.scroll_target;
        }

        if self.gfx.ensure_surface(self.hwnd).is_err() {
            return false;
        }
        let (left, right) = self.status();
        let tabs = self.tabs();
        let db_summary = self.library.official_summary();
        let Some(painter) = self.gfx.painter() else { return false };
        let surface = painter.s;
        let scale = self.scale();
        let viewer = self.shell.viewer;
        let (vw, vh) = self.viewer_size();
        let branches = self.branches();
        let doc = self.docs.get(self.active);
        let state = view::ViewState {
            doc: doc.map(|d| &d.bo),
            layout: &self.layout,
            options: &self.options,
            buttons: &self.buttons,
            counts: &self.counts,
            ordinals: doc.map_or(&[], |d| d.ordinals.as_slice()),
            location: doc.map_or("", |d| d.location.as_str()),
            heading: doc.and_then(|d| d.heading.as_deref()),
            selected: doc.and_then(|d| Some((d.side, d.selected?))),
            // Aligned to physical pixels: sharp text, and glyphs reusable across frames.
            scroll: (self.scroll * scale).round() / scale,
            hover: self.hover,
            dragging: matches!(self.drag, Some(Drag::Thumb(..))),
            menu_open: self.menu_open.is_some(),
            mouse: self.viewer_mouse(),
            drop: self.drop.as_ref(),
            info: self.file_info(),
            branches: &branches,
        };
        let shell_state = shell::State {
            rects: &self.shell,
            explorer: &self.explorer,
            panel: self.settings.panel,
            hover: self.shell_hover,
            menu_open: self.menu_open,
            tree_focused: self.focus == Focus::Tree,
            tabs: &tabs,
            active_tab: self.active,
            details: self.details.as_ref(),
            recent: &self.settings.recent,
            replays_dir: self.explorer.root(),
            error: self.error.as_deref(),
            dragging_splitter: matches!(self.drag, Some(Drag::Splitter(..))),
            dragging_editor_splitter: matches!(self.drag, Some(Drag::EditorSplitter(..))),
            mouse: self.mouse,
            status_left: &left,
            status_right: &right,
            list: &self.library.rows,
            list_scroll: self.library.scroll,
            list_selected: self.library.selected,
            search: &self.library.search,
            search_focused: self.search_focused,
            study_open: self.library.study.is_some(),
            db_summary: &db_summary,
        };
        let t = Instant::now();
        let result = unsafe {
            surface.target.BeginDraw();
            surface.target.Clear(Some(&gfx::rgba(theme::BG, 1.0)));
            shell::clear_race_icons();
            if doc.is_some() {
                // The viewer draws in its own coordinates, clipped to its area.
                painter.clip(viewer);
                painter.translate(viewer.left, viewer.top);
                view::paint(&painter, &self.gfx, &state, vw, vh);
                painter.reset_transform();
                painter.unclip();
            }
            shell::paint(&painter, &self.gfx, &shell_state, w, h);
            if self.shell.editor.is_some()
                && let Some(d) = doc
            {
                let view = crate::document::editing::edited_side(d);
                editor::paint(
                    &painter,
                    &self.gfx,
                    &self.editor_rects,
                    view.as_deref(),
                    d.file.as_ref(),
                    d.selected,
                    &self.editor,
                    self.editor_hover,
                );
            }
            if let Some(dlg) = &self.dialog {
                // Only the dialog's own icons can be pointed at.
                shell::clear_race_icons();
                dlg.paint(&painter, &self.gfx, w, h, self.dialog_hover);
            }
            shell::paint_race_tip(&painter, &self.gfx, self.mouse);
            let issued = t.elapsed().as_secs_f64() * 1000.0;
            let r = surface.target.EndDraw(None, None);
            self.frame_ms = t.elapsed().as_secs_f64() * 1000.0;
            let r = r.and_then(|_| surface.present(sync));
            let total = t.elapsed().as_secs_f64() * 1000.0;
            self.prof = [issued, self.frame_ms - issued, total - self.frame_ms];
            self.frames += 1;
            r
        };
        // Device lost (driver restarted, etc.): recreate it on the next paint.
        if let Err(e) = result
            && [D2DERR_RECREATE_TARGET, DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET].contains(&e.code())
        {
            self.gfx.discard_surface();
            self.invalidate();
            return false;
        }
        if animating {
            self.invalidate();
        }
        true
    }

    /// Handles `WM_PAINT`: draws, records the start-up time after the first
    /// frame, and finishes laying out the card texts.
    pub fn paint(&mut self) {
        let first = self.startup_ms.is_none();
        let drawn = self.render(1);
        if drawn && first {
            let ms = self.started.elapsed().as_secs_f64() * 1000.0;
            self.startup_ms = Some(ms);
            // Automated measurement (scripts/measure.ps1) appends it to a file.
            if let Some(path) = std::env::var_os("BO_STARTUP_LOG") {
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                    let _ = writeln!(f, "{ms:.1}");
                }
            }
            // Repaint once to show the measured start-up time.
            self.invalidate();
        }
        if drawn {
            self.finish_prewarm();
        }
    }

    /// Lays out the remaining card texts, if any are pending.
    pub fn finish_prewarm(&mut self) {
        if std::mem::take(&mut self.prewarm_pending)
            && let Some(d) = self.docs.get(self.active)
        {
            view::prewarm(&self.gfx, &d.bo, &self.layout, None);
        }
    }

    pub fn on_mouse_move(&mut self, x: f32, y: f32) {
        self.mouse = (x, y);
        if shell::race_hover_changed(self.mouse) {
            self.invalidate();
        }
        if self.dialog.is_some() {
            return self.dialog_mouse_move(x, y);
        }
        if !self.tracking_mouse {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd,
                dwHoverTime: 0,
            };
            self.tracking_mouse = unsafe { TrackMouseEvent(&mut tme) }.is_ok();
        }
        match self.drag {
            Some(Drag::Thumb(a0, s0)) => {
                let (w, h) = self.viewer_size();
                let (vx, vy) = self.viewer_mouse();
                let l = &self.layout;
                if let Some(t) = view::scroll_thumb(l, self.scroll, w, h) {
                    let size = if l.horizontal { t.right - t.left } else { t.bottom - t.top };
                    let track = view::viewport_len(l, w, h) - 8.0 - size;
                    let per_px = self.max_scroll() / track.max(1.0);
                    let a = view::along(l, vx, vy);
                    self.scroll_to(s0 + (a - a0) * per_px, false);
                }
                return;
            }
            Some(Drag::EditorThumb(y0, s0)) => {
                if let (Some(r), Some(th)) = (self.shell.editor, self.editor_rects.thumb) {
                    let view_h = r.bottom - r.top;
                    let track = view_h - (th.bottom - th.top);
                    let content = self.editor_rects.content_h;
                    self.editor.scroll = (s0 + (y - y0) * (content - view_h) / track.max(1.0)).max(0.0);
                    self.layout_editor();
                    self.invalidate();
                }
                return;
            }
            Some(Drag::TreeThumb(y0, s0)) => {
                let tr = self.shell.tree;
                let view_h = tr.bottom - tr.top;
                let (rows, scroll) = self.list_metrics();
                let content = rows as f32 * explorer::ROW_H;
                if let Some(th) = shell::tree_thumb(&self.shell, rows, scroll) {
                    let track = view_h - (th.bottom - th.top);
                    let value = s0 + (y - y0) * (content - view_h) / track.max(1.0);
                    if self.settings.panel == Panel::Explorer {
                        self.explorer.scroll = value;
                        self.explorer.clamp_scroll(view_h);
                    } else {
                        self.library.scroll = value;
                        self.library.clamp_scroll(view_h);
                    }
                    self.invalidate();
                }
                return;
            }
            Some(Drag::Splitter(x0, w0)) => {
                let (w, _) = self.logical_size();
                self.settings.sidebar_w = (w0 + x - x0).clamp(shell::SIDEBAR_MIN, shell::max_sidebar(w));
                self.relayout();
                return;
            }
            Some(Drag::EditorSplitter(x0, w0)) => {
                let (w, _) = self.logical_size();
                // Dragging left widens the editor.
                self.settings.editor_w = (w0 - (x - x0)).clamp(shell::EDITOR_MIN, shell::max_editor(w));
                self.relayout();
                return;
            }
            Some(Drag::Step(event, a0)) => {
                let (vx, vy) = self.viewer_mouse();
                let a = view::along(&self.layout, vx, vy);
                if self.drop.is_some() || (a - a0).abs() > 5.0 {
                    let t = view::t_at(&self.layout, self.scroll, vx, vy);
                    let frame = self.layout.frame_at(t).unwrap_or(0);
                    let blocked = self.move_blocked(event, frame);
                    self.drop = Some(view::Drop { event, t, frame, blocked });
                    self.invalidate();
                }
                return;
            }
            None => {}
        }
        self.update_hover();
        // Tooltips follow the pointer.
        if matches!(self.hover, Hover::Card(_)) || self.shell_hover.and_then(shell::tooltip).is_some() {
            self.invalidate();
        }
    }

    pub fn on_mouse_leave(&mut self) {
        self.tracking_mouse = false;
        if self.drag.is_none() {
            self.mouse = (-1.0, -1.0);
            self.update_hover();
        }
    }

    /// Starts a drag that follows the pointer outside the window.
    pub(crate) fn start_drag(&mut self, d: Drag) {
        self.drag = Some(d);
        unsafe { SetCapture(self.hwnd) };
        self.invalidate();
    }

    /// Left button press. Returns what the window must do afterwards.
    pub fn on_mouse_down(&mut self, x: f32, y: f32, ctrl: bool) -> Option<Deferred> {
        self.mouse = (x, y);
        if self.dialog.is_some() {
            return self.dialog_mouse_down(x, y);
        }
        self.update_hover();
        if let Some(h) = self.editor_hover {
            self.focus = Focus::Viewer;
            return self.editor_click(h, x, false);
        }
        if !self.commit_field() {
            return None;
        }
        if let Some(h) = self.shell_hover {
            return self.shell_click(h);
        }
        if !self.in_viewer() {
            return None;
        }
        self.focus = Focus::Viewer;
        if self.bo_doc().is_some() {
            match self.hover {
                Hover::Branch(i) => {
                    let id = self.branches().get(i).map(|b| b.id.clone());
                    self.show_variation(id);
                    return None;
                }
                Hover::Card(i) => {
                    let c = &self.layout.cards[i];
                    let (player, event) = (c.player, c.event);
                    // A card of the other player of the file makes it the one edited.
                    if let Some(d) = self.docs.get_mut(self.active)
                        && d.file.is_some()
                        && player < d.bo.players.len()
                        && d.side != player
                    {
                        self.editor.end();
                        d.side = player;
                        d.selected = None;
                    }
                    let side = self.docs.get(self.active).map_or(0, |d| d.side);
                    let step = (player == side).then_some(event);
                    self.select_step(step);
                    // The step can be dragged to another moment.
                    if let Some(event) = step {
                        let (vx, vy) = self.viewer_mouse();
                        self.start_drag(Drag::Step(event, view::along(&self.layout, vx, vy)));
                    }
                }
                Hover::None => self.select_step(None),
                _ => {}
            }
        }
        let (w, h) = self.viewer_size();
        match self.hover {
            Hover::Button(i) => match self.buttons[i].action {
                Action::Menu(m) => return Some(Deferred::Menu(m)),
                Action::Save => return self.save(),
                Action::SaveAs => self.open_save_dialog(None),
                Action::Print => self.open_range_dialog(true),
                Action::TimeLimit => self.open_range_dialog(false),
                Action::AddOpponent => self.open_players_dialog(true, None),
                Action::CloseVariation => self.show_variation(None),
                a => self.apply(a, ctrl),
            },
            Hover::Scrollbar => {
                let (vx, vy) = self.viewer_mouse();
                let l = &self.layout;
                if let Some(t) = view::scroll_thumb(l, self.scroll, w, h) {
                    let a = view::along(l, vx, vy);
                    let (start, end) = if l.horizontal { (t.left, t.right) } else { (t.top, t.bottom) };
                    if a >= start && a <= end {
                        self.start_drag(Drag::Thumb(a, self.scroll));
                    } else {
                        // Click on the track: move one page towards the pointer.
                        let page = view::viewport_len(l, w, h) * 0.9;
                        self.scroll_by(if a < start { -page } else { page });
                    }
                }
            }
            _ => self.invalidate(),
        }
        None
    }

    /// A click outside the viewer.
    fn shell_click(&mut self, h: Hit) -> Option<Deferred> {
        match h {
            Hit::Menu(m) => return Some(Deferred::Menu(m)),
            Hit::Activity(p) => {
                if self.settings.sidebar_visible && self.settings.panel == p {
                    self.toggle_sidebar();
                } else {
                    self.focus = Focus::Tree;
                    self.show_panel(p);
                }
            }
            Hit::SideButton(SideButton::ChangeFolder) => return Some(Deferred::PickFolder),
            Hit::SideButton(SideButton::Refresh) => self.refresh_explorer(),
            Hit::SideButton(SideButton::CollapseAll) => {
                self.explorer.collapse_all();
                self.update_details();
                self.relayout();
            }
            Hit::SideButton(SideButton::Hide) => self.toggle_sidebar(),
            Hit::SideButton(SideButton::StudyNew) => return self.command(Command::StudyNew),
            Hit::SideButton(SideButton::StudyOpen) => return Some(Deferred::StudyOpenDialog),
            Hit::SideButton(SideButton::StudyAdd) => return self.study_add(),
            Hit::SideButton(SideButton::StudyExport) => {
                if self.library.study.is_some() {
                    return Some(Deferred::StudyExportDialog);
                }
                self.set_notice(s::tr().study_none_open.into());
            }
            Hit::SideButton(SideButton::DbDownload) => self.db_download(),
            Hit::SideButton(SideButton::DbAddToStudy) => self.db_add_to_study(),
            Hit::SideButton(SideButton::DbAddMine) => self.db_add_mine(),
            Hit::SideButton(SideButton::DbSuggest) => self.db_suggest(),
            Hit::Search => {
                self.focus = Focus::Tree;
                self.search_focused = true;
                self.invalidate();
            }
            Hit::Row(r) if self.settings.panel != Panel::Explorer => self.list_click(r),
            Hit::Row(r) => {
                self.focus = Focus::Tree;
                self.explorer.select_row(r);
                // A click on a folder opens or closes it.
                if let Some(n) = self.explorer.selected
                    && self.explorer.node(n).kind == Kind::Folder
                {
                    self.explorer.toggle(n);
                }
                self.update_details();
                self.relayout();
            }
            Hit::TreeScrollbar => {
                let (rows, scroll) = self.list_metrics();
                if let Some(th) = shell::tree_thumb(&self.shell, rows, scroll) {
                    let y = self.mouse.1;
                    if y >= th.top && y <= th.bottom {
                        self.start_drag(Drag::TreeThumb(y, scroll));
                    } else {
                        let view_h = self.shell.tree.bottom - self.shell.tree.top;
                        let page = view_h * 0.9 * if y < th.top { -1.0 } else { 1.0 };
                        if self.settings.panel == Panel::Explorer {
                            self.explorer.scroll += page;
                            self.explorer.clamp_scroll(view_h);
                        } else {
                            self.library.scroll += page;
                            self.library.clamp_scroll(view_h);
                        }
                        self.invalidate();
                    }
                }
            }
            Hit::Splitter => self.start_drag(Drag::Splitter(self.mouse.0, self.settings.sidebar_w)),
            Hit::EditorSplitter => self.start_drag(Drag::EditorSplitter(self.mouse.0, self.settings.editor_w)),
            Hit::Tab(i) => self.activate(i),
            Hit::TabClose(i) => return self.request_close(i),
            Hit::Start(StartItem::NewBuildOrder) => self.open_players_dialog(false, None),
            Hit::Start(StartItem::OpenStudy) => return Some(Deferred::StudyOpenDialog),
            Hit::Start(StartItem::NewStudy) => return self.command(Command::StudyNew),
            Hit::Start(StartItem::OpenReplay) => return Some(Deferred::OpenDialog),
            Hit::Start(_) => {
                self.focus = Focus::Tree;
                if self.explorer.selected.is_none() {
                    self.explorer.select_row(0);
                    self.update_details();
                }
                self.show_panel(Panel::Explorer);
            }
            Hit::Recent(i) => return self.command(Command::Recent(i)),
            Hit::Details(b) => {
                if let Some(p) = self.details_path() {
                    match b {
                        DetailButton::Open => self.open(&p.to_string_lossy()),
                        DetailButton::NewWindow => open_in_new_window(&p),
                    }
                }
            }
        }
        None
    }

    /// Double click: opens the file of a tree row.
    pub fn on_double_click(&mut self, x: f32, y: f32) {
        self.mouse = (x, y);
        if self.dialog.is_some() {
            return;
        }
        self.update_hover();
        // In the editor a quick second click counts as a click (adding the
        // same item twice), and selects all the text of a field.
        if let Some(h) = self.editor_hover {
            if matches!(h, editor::Hit::Field(f) if self.editor.focus == Some(f)) {
                self.editor.anchor = 0;
                self.editor.caret = self.editor.text.len();
                self.invalidate();
            } else {
                self.editor_click(h, x, false);
            }
            return;
        }
        if let Some(Hit::Row(r)) = self.shell_hover
            && self.settings.panel != Panel::Explorer
        {
            self.list_open(r);
            return;
        }
        if let Some(Hit::Row(r)) = self.shell_hover
            && let Some(&n) = self.explorer.rows.get(r)
            && self.explorer.node(n).kind != Kind::Folder
        {
            let path = self.explorer.node(n).path.clone();
            self.open(&path.to_string_lossy());
        }
    }

    /// Middle click: closes a tab.
    pub fn on_middle_click(&mut self, x: f32, y: f32) -> Option<Deferred> {
        self.mouse = (x, y);
        if self.dialog.is_some() {
            return None;
        }
        self.update_hover();
        if let Some(Hit::Tab(i) | Hit::TabClose(i)) = self.shell_hover {
            return self.request_close(i);
        }
        None
    }

    pub fn on_mouse_up(&mut self) {
        if let Some(d) = self.drag.take() {
            unsafe {
                let _ = ReleaseCapture();
            }
            if let (Drag::Step(..), Some(drop)) = (d, self.drop.take()) {
                self.drop_step(drop.event, drop.frame);
            }
            if matches!(d, Drag::Splitter(..) | Drag::EditorSplitter(..)) {
                self.settings.save();
            }
            self.update_hover();
            self.invalidate();
        }
    }

    /// Mouse wheel: scrolls the tree or the viewer, or zooms around the
    /// pointer with Ctrl.
    pub fn on_wheel(&mut self, notches: f32, x: f32, y: f32, ctrl: bool) {
        self.mouse = (x, y);
        if self.dialog.is_some() {
            return;
        }
        if let Some(r) = self.shell.editor
            && contains(&r, x, y)
        {
            self.editor.scroll = (self.editor.scroll - notches * 60.0).max(0.0);
            self.layout_editor();
            self.update_hover();
            self.invalidate();
            return;
        }
        if self.shell.sidebar.is_some() && contains(&self.shell.tree, x, y) {
            let view_h = self.shell.tree.bottom - self.shell.tree.top;
            if self.settings.panel == Panel::Explorer {
                self.explorer.scroll -= notches * 3.0 * explorer::ROW_H;
                self.explorer.clamp_scroll(view_h);
            } else {
                self.library.scroll -= notches * 3.0 * explorer::ROW_H;
                self.library.clamp_scroll(view_h);
            }
            self.update_hover();
            self.invalidate();
            return;
        }
        if !self.in_viewer() {
            return;
        }
        if ctrl {
            let (vx, vy) = self.viewer_mouse();
            let anchor = view::along(&self.layout, vx, vy);
            self.set_zoom(self.options.zoom * ZOOM_STEP.powf(notches), Some(anchor));
        } else {
            self.scroll_by(-notches * 120.0);
        }
    }

    /// The window came back to the front: new replays may have appeared.
    pub fn on_activate(&mut self) {
        if self.explorer.exists() {
            let before = self.explorer.rows.len();
            self.explorer.refresh();
            if self.explorer.rows.len() != before {
                self.relayout();
            }
        }
    }

    /// Keyboard shortcuts. Returns what the window must do afterwards.
    pub fn on_key(&mut self, key: u16, ctrl: bool, shift: bool) -> Option<Deferred> {
        if self.dialog.is_some() {
            return self.dialog_key(key, ctrl, shift);
        }
        let k = VIRTUAL_KEY(key);
        // Letters typed in the search box are not shortcuts (they arrive as WM_CHAR).
        if self.search_focused && !ctrl && k != VK_F1 && k != VK_F5 {
            return None;
        }
        if let Some(r) = self.editor_key(k, ctrl, shift) {
            return r;
        }
        if ctrl {
            let c = match k {
                VK_Z => Command::Undo,
                VK_Y => Command::Redo,
                VK_O => Command::Open,
                VK_N => Command::New,
                VK_S if shift => Command::SaveAs,
                VK_S => Command::Save,
                VK_P => Command::Print,
                VK_W | VK_F4 => Command::Close,
                VK_B => Command::Explorer,
                VK_TAB if !self.docs.is_empty() => {
                    let n = self.docs.len();
                    self.activate(if shift { (self.active + n - 1) % n } else { (self.active + 1) % n });
                    return None;
                }
                _ => return None,
            };
            return self.command(c);
        }
        match k {
            VK_F1 => return self.command(Command::Shortcuts),
            VK_F4 => return self.command(Command::Editor),
            VK_F5 => return self.command(Command::Refresh),
            VK_DELETE if self.focus == Focus::Tree && self.settings.panel == Panel::Study && self.shell.sidebar.is_some() => {
                self.list_delete();
                return None;
            }
            VK_DELETE if self.bo_doc().is_some_and(|d| d.selected.is_some()) && self.focus == Focus::Viewer => {
                return self.command(Command::DeleteStep);
            }
            VK_ESCAPE if self.bo_doc().is_some_and(|d| d.selected.is_some()) && self.focus == Focus::Viewer => {
                self.select_step(None);
                return None;
            }
            _ => {}
        }
        let list = self.focus == Focus::Tree && self.shell.sidebar.is_some() && self.settings.panel != Panel::Explorer;
        if list {
            let lk = match k {
                VK_UP => explorer::Key::Up,
                VK_DOWN => explorer::Key::Down,
                VK_LEFT => explorer::Key::Left,
                VK_RIGHT => explorer::Key::Right,
                VK_HOME => explorer::Key::Home,
                VK_END => explorer::Key::End,
                VK_PRIOR => explorer::Key::PageUp,
                VK_NEXT => explorer::Key::PageDown,
                VK_RETURN => explorer::Key::Enter,
                VK_ESCAPE if self.doc().is_some() => {
                    self.focus = Focus::Viewer;
                    self.invalidate();
                    return None;
                }
                _ => return None,
            };
            self.list_key(lk);
            return None;
        }
        let tree = self.focus == Focus::Tree && self.shell.sidebar.is_some() && self.settings.panel == Panel::Explorer;
        if tree || self.doc().is_none() {
            let ek = match k {
                VK_UP => explorer::Key::Up,
                VK_DOWN => explorer::Key::Down,
                VK_LEFT => explorer::Key::Left,
                VK_RIGHT => explorer::Key::Right,
                VK_HOME => explorer::Key::Home,
                VK_END => explorer::Key::End,
                VK_PRIOR => explorer::Key::PageUp,
                VK_NEXT => explorer::Key::PageDown,
                VK_RETURN => explorer::Key::Enter,
                VK_ESCAPE if self.doc().is_some() => {
                    self.focus = Focus::Viewer;
                    self.invalidate();
                    return None;
                }
                _ => return None,
            };
            self.shell.sidebar?;
            self.focus = Focus::Tree;
            let view_h = self.shell.tree.bottom - self.shell.tree.top;
            let open = self.explorer.key(ek, view_h);
            self.update_details();
            self.relayout();
            if let Some(p) = open {
                self.open(&p.to_string_lossy());
            }
            return None;
        }
        let (w, h) = self.viewer_size();
        let page = view::viewport_len(&self.layout, w, h) * 0.9;
        match k {
            VK_NEXT | VK_SPACE => self.scroll_by(page),
            VK_PRIOR => self.scroll_by(-page),
            VK_DOWN | VK_RIGHT => self.scroll_by(ARROW_STEP),
            VK_UP | VK_LEFT => self.scroll_by(-ARROW_STEP),
            VK_HOME => self.scroll_to(0.0, true),
            VK_END => self.scroll_to(f32::MAX, true),
            VK_OEM_PLUS | VK_ADD => self.apply(Action::ZoomIn, false),
            VK_OEM_MINUS | VK_SUBTRACT => self.apply(Action::ZoomOut, false),
            VK_0 | VK_NUMPAD0 => self.apply(Action::ZoomReset, false),
            VK_V => {
                let m = if self.options.mode == ViewMode::Common { ViewMode::Separate } else { ViewMode::Common };
                self.apply(Action::View(m), false);
            }
            VK_O => {
                let shown = self.layout.mode == ViewMode::Common;
                let or = match self.options.orientation {
                    // From the columns, O brings back the common view as it was.
                    _ if !shown => self.options.orientation,
                    Orientation::Vertical => Orientation::Horizontal,
                    Orientation::Horizontal => Orientation::Vertical,
                };
                self.apply(Action::Orientation(or), false);
            }
            VK_D => self.apply(Action::Durations, false),
            VK_W => self.apply(Action::Toggle(Filter::Workers), false),
            VK_U => self.apply(Action::Toggle(Filter::Units), false),
            VK_B => self.apply(Action::Toggle(Filter::Buildings), false),
            VK_R => self.apply(Action::Toggle(Filter::Research), false),
            VK_C => self.apply(Action::Toggle(Filter::Cancelled), false),
            VK_F => self.apply(Action::Toggle(Filter::Failed), false),
            VK_T => self.open_range_dialog(false),
            _ if (VK_1.0..=VK_8.0).contains(&key) => self.apply(Action::Player((key - VK_1.0) as usize), false),
            _ => {}
        }
        None
    }

    /// The viewer's area, in logical window pixels.
    pub fn viewer_rect(&self) -> D2D_RECT_F {
        rect(self.shell.viewer.left, self.shell.viewer.top, self.shell.viewer.right, self.shell.viewer.bottom)
    }
}

/// Reads a `.bo` file from its bytes.
fn read_bo(bytes: &[u8]) -> Result<BoFile, String> {
    BoFile::parse(&String::from_utf8_lossy(bytes)).map_err(|e| s::bo_error(&e))
}

/// Matchup of a build order: the one written, or the player's race alone.
fn matchup_of(f: &BoFile, race: replay::header::Race) -> String {
    if f.matchup.is_empty() { race.letter().to_string() } else { f.matchup.clone() }
}

/// Header of a build order in the viewer: title · length · matchup.
pub fn bo_heading(f: &BoFile, bo: &BuildOrder, file_name: &str) -> String {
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
pub fn credit_line(f: &BoFile) -> Option<String> {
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
pub fn explorer_roots(st: &Settings) -> Vec<PathBuf> {
    let mut roots = vec![st.replays_dir()];
    let lib = settings::library_dir();
    if lib.is_dir() && !roots.iter().any(|r| settings::same_path(r, &lib)) {
        roots.push(lib);
    }
    roots
}

impl App {
    /// Opens the print view of the active document: the steps the viewer
    /// shows (same filters), each chosen player's, then the variations.
    /// `o` is the viewer's options with the players and the range chosen
    /// in the print dialog.
    pub fn print_doc(&mut self, o: &Options, variations: bool) {
        use crate::ui::print::{Row, Section};
        let Some(d) = self.docs.get(self.active) else { return };
        let rows_of = |events: &[replay::build_order::Event], race: replay::header::Race, from: usize| -> Vec<Row> {
            let worker = replay::data::worker(race);
            let cards = o.cards_of(events, worker);
            events
                .iter()
                .enumerate()
                .skip(from)
                .filter(|(i, e)| cards[*i] > 0 && o.shows(e, worker))
                .map(|(_, e)| Row {
                    supply_x2: e.supply_x2,
                    cap_x2: e.supply_cap_x2,
                    item: e.item,
                    level: e.level,
                    frame: e.frame,
                    scout: e.item == replay::build_order::Item::Scout,
                })
                .collect()
        };
        // What the viewer shows (a variation and its opponent, or the main
        // line and its opponent), only the players chosen.
        let shown = &d.bo;
        let mut sections = Vec::new();
        let mut own_chosen = false;
        for (i, p) in shown.players.iter().enumerate() {
            if !o.visible.get(i).copied().unwrap_or(true) {
                continue;
            }
            own_chosen |= !p.reference;
            let title = if shown.players.len() > 1 || d.file.is_none() { p.player.name.clone() } else { s::tr().var_main.to_owned() };
            let rows = rows_of(&p.events, p.player.race, 0);
            sections.push(Section { title, note: String::new(), rows });
        }
        // The main line's variations, when asked for and its own player is chosen.
        if let Some(f) = d.file.as_ref().filter(|_| variations && own_chosen && d.variation.is_none()) {
            for v in &f.variations {
                let bo = f.to_build_order_with(Some(&v.id), &|_| None, s::tr().var_word);
                let Some(p) = bo.players.iter().find(|p| !p.reference) else { continue };
                let from = f.shared_steps(&v.id);
                let title = if v.name.is_empty() { v.id.clone() } else { format!("{} · {}", v.id, v.name) };
                sections.push(Section { title, note: v.trigger.clone(), rows: rows_of(&p.events, p.player.race, from) });
            }
        }
        sections.retain(|s| !s.rows.is_empty());
        if sections.is_empty() {
            self.set_notice(s::tr().print_empty.to_owned());
            return;
        }
        let title = d.file.as_ref().map(|f| f.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| d.file_name.clone());
        let mut sub = d.file.as_ref().map(|f| f.matchup.clone()).unwrap_or_default();
        if let Some(c) = d.file.as_ref().and_then(credit_line) {
            sub = if sub.is_empty() { c } else { format!("{sub} · {c}") };
        }
        let html = crate::ui::print::page(&title, &sub, &sections);
        let dir = std::env::temp_dir().join("Build Order Studio");
        let stem: String = d.file_name.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect();
        let path = dir.join(format!("{stem}-print.html"));
        if std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, html)).is_err() {
            self.set_notice(s::tr().print_failed.to_owned());
            return;
        }
        crate::ui::panels::open_url(&path.to_string_lossy());
    }
}

/// An answer to the unsaved-changes question.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    Yes,
    No,
    Cancel,
}
