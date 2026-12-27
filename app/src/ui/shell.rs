//! The window around the viewer: menu bar,
//! activity bar, side bar (file explorer or study, with the details of the
//! selected file), a splitter to resize it, document tabs, the start page
//! when nothing is open, and the status bar.
//!
//! ```text
//! ┌──────────────────────────────────────────────────────────┐
//! │ File  Study  View  Language  Help                         │ menu bar
//! ├──┬───────────────┬┬───────────────────────────────────────┤
//! │▌ │ EXPLORER  ⟳ ‹ ││ game1.rep ×  game2.rep                 │ tabs
//! │  │ ▾ Replays     ││┌─────────────────────────────────────┐│
//! │  │   ▸ 2026      │││ viewer (see `view`)                 ││
//! │  │   ▶ game1.rep │││                                     ││
//! │  │───────────────│││                                     ││
//! │  │ details       ││└─────────────────────────────────────┘│
//! ├──┴───────────────┴┴───────────────────────────────────────┤
//! │ status bar                                                │
//! └──────────────────────────────────────────────────────────┘
//! ```
//!
//! Positions are computed by [`layout`] when the size or the contents change;
//! [`paint`] only draws them and [`hit`] finds what is under the pointer.
//!
//! | Module | Purpose |
//! | --- | --- |
//! | `sidebar` | The file tree, the panel lists and the details box |
//! | `start` | The start page |

mod sidebar;
mod start;
use sidebar::paint_sidebar;
pub(crate) use sidebar::{paint_wrapped, paint_wrapped_in, tree_thumb};
pub(crate) use start::StartItem;
use start::{paint_start, start_page};

use std::path::{Path, PathBuf};

use replay::header::Race;
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;

use crate::platform::gfx::{Gfx, Painter, rect, rgba};
use crate::services::library;
use crate::settings::Panel;
use crate::strings as s;
use crate::ui::explorer::{self, Explorer, Kind};
use crate::ui::menu::{self, Menu};
use crate::ui::theme::{ACCENT, ACTIVITY, BG, BORDER, CARD_HOVER, FAINT, FOLDER, MUTED, PANEL, PURPLE, SUCCESS, TEXT, TOOLTIP};
use crate::ui::view::centered;

/// Height of the menu bar.
pub(crate) const MENU_H: f32 = 30.0;
/// Height of the status bar.
pub(crate) const STATUS_H: f32 = 26.0;
/// Width of the activity bar (the panel buttons on the far left).
pub(crate) const ACTIVITY_W: f32 = 44.0;
/// Height of the document tabs.
pub(crate) const TABS_H: f32 = 34.0;
/// Height of the side bar header.
const SIDE_HEAD_H: f32 = 34.0;
/// Height of the details of the selected file.
const DETAILS_H: f32 = 172.0;
/// Narrowest side bar, and narrowest viewer the side bar leaves.
pub(crate) const SIDEBAR_MIN: f32 = 200.0;
pub(crate) const VIEWER_MIN: f32 = 440.0;
/// Width of the strip where the splitter can be grabbed.
const SPLIT_GRAB: f32 = 6.0;
/// Width of the side bar's scroll bar.
const TREE_SCROLL_W: f32 = 8.0;

// Interface icons: code points that Segoe Fluent Icons (Windows 11) and
// Segoe MDL2 Assets (Windows 10) both draw the same way.
const ICON_FOLDER: &str = "\u{F12B}";
const ICON_FOLDER_OPEN: &str = "\u{ED25}";
const ICON_REPLAY: &str = "\u{E714}";
const ICON_BUILD_ORDER: &str = "\u{E8FD}";
const ICON_STUDY: &str = "\u{E8F1}";
const ICON_CHEVRON_RIGHT: &str = "\u{E76C}";
const ICON_CHEVRON_DOWN: &str = "\u{E70D}";
const ICON_CHANGE_FOLDER: &str = "\u{EC50}";
const ICON_REFRESH: &str = "\u{E72C}";
const ICON_COLLAPSE: &str = "\u{E70E}";
const ICON_HIDE: &str = "\u{E8A0}";
const ICON_CLOSE: &str = "\u{E711}";
const ICON_NEW_WINDOW: &str = "\u{E8A7}";
const ICON_NEW: &str = "\u{E710}";
const ICON_DATABASE: &str = "\u{E81E}";
const ICON_OPEN: &str = "\u{E8E5}";
const ICON_EXPORT: &str = "\u{E72D}";
const ICON_DOWNLOAD: &str = "\u{E896}";
const ICON_ADD_STUDY: &str = "\u{E8F4}";
const ICON_SUGGEST: &str = "\u{E8BD}";
const ICON_SEARCH: &str = "\u{E721}";
const ICON_LINK: &str = "\u{E71B}";
const ICON_NEW_STUDY: &str = "\u{E8A5}";
/// Height of the search box of the Database panel.
const SEARCH_H: f32 = 34.0;

/// Buttons of the side bar header.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SideButton {
    ChangeFolder,
    Refresh,
    CollapseAll,
    Hide,
    StudyNew,
    StudyOpen,
    StudyAdd,
    StudyExport,
    DbDownload,
    #[expect(dead_code, reason = "off until the collaborators' work returns")]
    DbAddToStudy,
    DbAddMine,
    #[expect(dead_code, reason = "off until the collaborators' work returns")]
    DbSuggest,
}

/// Buttons of the details of the selected file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum DetailButton {
    Open,
    NewWindow,
}

/// What is under the pointer outside the viewer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Hit {
    Menu(Menu),
    Activity(Panel),
    SideButton(SideButton),
    /// A row of the tree (index into `Explorer::rows`).
    Row(usize),
    TreeScrollbar,
    /// The search box of the Database panel.
    Search,
    Splitter,
    /// The splitter between the viewer and the build order editor.
    EditorSplitter,
    Tab(usize),
    TabClose(usize),
    Start(StartItem),
    Recent(usize),
    Details(DetailButton),
}

/// Details of the file selected in the explorer.
pub(crate) enum Details {
    /// A replay or a build order.
    File {
        kind: Kind,
        name: String,
        map: String,
        summary: String,
        date: String,
        players: Vec<crate::ui::view::PlayerLabel>,
    },
    Folder {
        name: String,
        count: usize,
    },
    /// A study file: double click or Open shows it in the Study panel.
    Study {
        name: String,
        lines: Vec<String>,
    },
    /// A build order of a database: its matchup, names and counters.
    Entry {
        name: String,
        lines: Vec<String>,
    },
    Error {
        name: String,
        message: String,
    },
}

/// A document tab.
pub(crate) struct Tab {
    pub title: String,
    pub kind: Kind,
}

/// What [`layout`] needs to know.
pub(crate) struct Input<'a> {
    pub sidebar: Option<f32>,
    pub panel: Panel,
    pub details: bool,
    pub tabs: &'a [Tab],
    pub recent: usize,
    /// The active document shows the build order editor.
    pub editor: bool,
    /// Width of the build order editor.
    pub editor_w: f32,
}

/// Positions of everything outside the viewer.
#[derive(Default)]
pub(crate) struct Rects {
    pub menu: Vec<(Menu, D2D_RECT_F)>,
    pub activity: Vec<(Panel, D2D_RECT_F)>,
    pub sidebar: Option<D2D_RECT_F>,
    pub side_buttons: Vec<(SideButton, D2D_RECT_F)>,
    pub tree: D2D_RECT_F,
    /// Search box above the list (Database panel).
    pub search: Option<D2D_RECT_F>,
    pub details: Option<D2D_RECT_F>,
    pub detail_buttons: Vec<(DetailButton, D2D_RECT_F)>,
    pub splitter: Option<D2D_RECT_F>,
    /// Where the editor's splitter can be grabbed.
    pub editor_splitter: Option<D2D_RECT_F>,
    /// Each tab and its close button.
    pub tabs: Vec<(D2D_RECT_F, D2D_RECT_F)>,
    /// Document area: tabs and viewer, or the start page.
    pub doc: D2D_RECT_F,
    pub viewer: D2D_RECT_F,
    /// The build order editor, right of the viewer.
    pub editor: Option<D2D_RECT_F>,
    pub start: Vec<(StartItem, D2D_RECT_F)>,
    pub recent: Vec<(usize, D2D_RECT_F)>,
    pub status: D2D_RECT_F,
}

fn contains(r: &D2D_RECT_F, x: f32, y: f32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

/// Largest side bar width that leaves the viewer its minimum.
/// Narrowest build order editor.
pub(crate) const EDITOR_MIN: f32 = 280.0;

/// Widest build order editor for a document area `width` wide: the viewer keeps half its minimum.
pub(crate) fn max_editor(width: f32) -> f32 {
    (width - VIEWER_MIN / 2.0).max(EDITOR_MIN)
}

pub(crate) fn max_sidebar(width: f32) -> f32 {
    (width - ACTIVITY_W - VIEWER_MIN).max(SIDEBAR_MIN)
}

/// Lays out the window for a client area of `width` x `height` logical pixels.
pub(crate) fn layout(g: &Gfx, inp: &Input, width: f32, height: f32) -> Rects {
    let f = &g.fonts;
    let mut r = Rects::default();
    let body_top = MENU_H;
    let body_bottom = height - STATUS_H;

    let mut mx = 6.0;
    for m in Menu::ALL {
        let w = g.measure(&menu::plain(m.title()), &f.body) + 20.0;
        r.menu.push((m, rect(mx, 3.0, mx + w, MENU_H - 3.0)));
        mx += w + 2.0;
    }
    for (i, p) in [Panel::Explorer, Panel::Study, Panel::Database].into_iter().enumerate() {
        let y = body_top + 4.0 + i as f32 * 46.0;
        r.activity.push((p, rect(0.0, y, ACTIVITY_W, y + 44.0)));
    }

    let mut doc_left = ACTIVITY_W;
    if let Some(w) = inp.sidebar {
        let w = w.clamp(SIDEBAR_MIN, max_sidebar(width));
        let side = rect(ACTIVITY_W, body_top, ACTIVITY_W + w, body_bottom);
        r.sidebar = Some(side);
        // Header buttons, right-aligned.
        let buttons: &[SideButton] = match inp.panel {
            Panel::Explorer => &[SideButton::ChangeFolder, SideButton::Refresh, SideButton::CollapseAll, SideButton::Hide],
            Panel::Study => &[SideButton::StudyNew, SideButton::StudyOpen, SideButton::StudyAdd, SideButton::StudyExport, SideButton::Hide],
            Panel::Database => {
                // Adding to the official database waits for the collaborators' work.
                &[SideButton::DbDownload, SideButton::DbAddMine, SideButton::Hide]
            }
        };
        let mut bx = side.right - 6.0;
        for &b in buttons.iter().rev() {
            r.side_buttons.push((b, rect(bx - 26.0, body_top + 4.0, bx, body_top + 30.0)));
            bx -= 28.0;
        }
        let mut tree_top = body_top + SIDE_HEAD_H;
        if inp.panel == Panel::Database {
            // A summary line, then the search box.
            tree_top += 22.0;
            r.search = Some(rect(side.left + 10.0, tree_top, side.right - 10.0, tree_top + SEARCH_H - 6.0));
            tree_top += SEARCH_H;
        }
        let details_top = if inp.details { body_bottom - DETAILS_H } else { body_bottom };
        r.tree = rect(side.left, tree_top, side.right, details_top.max(tree_top));
        if details_top < body_bottom {
            let d = rect(side.left, details_top, side.right, body_bottom);
            r.details = Some(d);
            let (y0, y1) = (d.bottom - 42.0, d.bottom - 12.0);
            let nw = 40.0;
            r.detail_buttons.push((DetailButton::Open, rect(d.left + 12.0, y0, d.right - 18.0 - nw, y1)));
            r.detail_buttons.push((DetailButton::NewWindow, rect(d.right - 12.0 - nw, y0, d.right - 12.0, y1)));
        }
        r.splitter = Some(rect(side.right - SPLIT_GRAB / 2.0, body_top, side.right + SPLIT_GRAB / 2.0, body_bottom));
        doc_left = side.right + 1.0;
    }

    r.doc = rect(doc_left, body_top, width, body_bottom);
    r.status = rect(0.0, body_bottom, width, height);
    if inp.tabs.is_empty() {
        r.viewer = r.doc;
        start_page(inp, &mut r);
    } else {
        let widths: Vec<f32> = inp.tabs.iter().map(|t| (g.measure(&t.title, &f.body) + 64.0).clamp(110.0, 240.0)).collect();
        let total: f32 = widths.iter().sum();
        let room = width - doc_left - 8.0;
        let k = if total > room { room / total } else { 1.0 };
        let mut x = doc_left;
        for w in widths {
            let w = (w * k).max(70.0);
            let tab = rect(x, body_top, x + w, body_top + TABS_H);
            let close = rect(tab.right - 28.0, tab.top + 7.0, tab.right - 8.0, tab.bottom - 7.0);
            r.tabs.push((tab, close));
            x += w;
        }
        r.viewer = rect(doc_left, body_top + TABS_H, width, body_bottom);
        if inp.editor {
            let left = (width - inp.editor_w.clamp(EDITOR_MIN, max_editor(width - doc_left))).max(doc_left + VIEWER_MIN / 2.0);
            r.editor = Some(rect(left, body_top + TABS_H, width, body_bottom));
            r.editor_splitter = Some(rect(left - SPLIT_GRAB / 2.0, body_top + TABS_H, left + SPLIT_GRAB / 2.0, body_bottom));
            r.viewer.right = left;
        }
    }
    r
}

/// What is under the pointer, outside the viewer.
/// `rows` and `scroll` belong to the list the side bar shows (the explorer's
/// or the panel's).
pub(crate) fn hit(r: &Rects, rows: usize, scroll: f32, x: f32, y: f32) -> Option<Hit> {
    if let Some(&(m, _)) = r.menu.iter().find(|(_, b)| contains(b, x, y)) {
        return Some(Hit::Menu(m));
    }
    if let Some(&(p, _)) = r.activity.iter().find(|(_, b)| contains(b, x, y)) {
        return Some(Hit::Activity(p));
    }
    if let Some(s) = r.splitter
        && contains(&s, x, y)
    {
        return Some(Hit::Splitter);
    }
    if let Some(s) = r.editor_splitter
        && contains(&s, x, y)
    {
        return Some(Hit::EditorSplitter);
    }
    if let Some(&(b, _)) = r.side_buttons.iter().find(|(_, b)| contains(b, x, y)) {
        return Some(Hit::SideButton(b));
    }
    if let Some(&(b, _)) = r.detail_buttons.iter().find(|(_, b)| contains(b, x, y)) {
        return Some(Hit::Details(b));
    }
    if let Some(sr) = r.search
        && contains(&sr, x, y)
    {
        return Some(Hit::Search);
    }
    if r.sidebar.is_some() && contains(&r.tree, x, y) {
        if x >= r.tree.right - TREE_SCROLL_W - 2.0 && tree_thumb(r, rows, scroll).is_some() {
            return Some(Hit::TreeScrollbar);
        }
        let row = ((y - r.tree.top + scroll) / explorer::ROW_H) as usize;
        return (row < rows).then_some(Hit::Row(row));
    }
    for (i, (tab, close)) in r.tabs.iter().enumerate() {
        if contains(close, x, y) {
            return Some(Hit::TabClose(i));
        }
        if contains(tab, x, y) {
            return Some(Hit::Tab(i));
        }
    }
    if let Some(&(item, _)) = r.start.iter().find(|(_, b)| contains(b, x, y)) {
        return Some(Hit::Start(item));
    }
    if let Some(&(i, _)) = r.recent.iter().find(|(_, b)| contains(b, x, y)) {
        return Some(Hit::Recent(i));
    }
    None
}

/// Short help shown next to the pointer for icon buttons.
pub(crate) fn tooltip(h: Hit) -> Option<&'static str> {
    let t = s::tr();
    Some(match h {
        Hit::Activity(Panel::Explorer) => t.panel_explorer_tip,
        Hit::Activity(Panel::Study) => t.panel_study,
        Hit::Activity(Panel::Database) => t.panel_database,
        Hit::SideButton(SideButton::StudyNew) => t.tip_study_new,
        Hit::SideButton(SideButton::StudyOpen) => t.tip_study_open,
        Hit::SideButton(SideButton::StudyAdd) => t.tip_study_add,
        Hit::SideButton(SideButton::StudyExport) => t.tip_study_export,
        Hit::SideButton(SideButton::DbDownload) => t.tip_db_download,
        Hit::SideButton(SideButton::DbAddToStudy) => t.tip_db_add_to_study,
        Hit::SideButton(SideButton::DbAddMine) => t.tip_db_add_mine,
        Hit::SideButton(SideButton::DbSuggest) => t.tip_db_suggest,
        Hit::SideButton(SideButton::ChangeFolder) => t.explorer_change_folder,
        Hit::SideButton(SideButton::Refresh) => t.explorer_refresh,
        Hit::SideButton(SideButton::CollapseAll) => t.explorer_collapse,
        Hit::SideButton(SideButton::Hide) => t.explorer_hide,
        Hit::Details(DetailButton::NewWindow) => t.details_new_window,
        Hit::TabClose(_) => t.tab_close,
        _ => return None,
    })
}

/// Everything [`paint`] needs for one frame.
#[expect(clippy::struct_excessive_bools, reason = "each flag shows or hides its own part of the window")]
pub(crate) struct State<'a> {
    pub rects: &'a Rects,
    pub explorer: &'a Explorer,
    pub panel: Panel,
    pub hover: Option<Hit>,
    pub menu_open: Option<Menu>,
    /// The tree has the keyboard.
    pub tree_focused: bool,
    pub tabs: &'a [Tab],
    pub active_tab: usize,
    pub details: Option<&'a Details>,
    pub recent: &'a [PathBuf],
    pub replays_dir: &'a Path,
    pub error: Option<&'a str>,
    pub dragging_splitter: bool,
    pub dragging_editor_splitter: bool,
    pub mouse: (f32, f32),
    pub status_left: &'a str,
    pub status_right: &'a str,
    /// Rows of the Study or Database panel.
    pub list: &'a [library::Row],
    pub list_scroll: f32,
    pub list_selected: Option<usize>,
    pub search: &'a str,
    pub search_focused: bool,
    pub study_open: bool,
    /// The official database's version and size, or that it is missing.
    pub db_summary: &'a str,
}

/// Icon and colour of a kind of file.
fn kind_icon(k: Kind, open: bool) -> (&'static str, u32) {
    match k {
        Kind::Folder => (if open { ICON_FOLDER_OPEN } else { ICON_FOLDER }, FOLDER),
        Kind::Replay => (ICON_REPLAY, ACCENT),
        Kind::BuildOrder => (ICON_BUILD_ORDER, SUCCESS),
        Kind::Study => (ICON_STUDY, PURPLE),
    }
}

/// Draws everything outside the viewer.
pub(crate) fn paint(p: &Painter, g: &Gfx, st: &State, width: f32, height: f32) {
    let f = &g.fonts;
    let r = st.rects;
    let lit = |h: Hit| st.hover == Some(h);

    // Menu bar.
    p.fill(rect(0.0, 0.0, width, MENU_H), rgba(PANEL, 1.0));
    p.fill(rect(0.0, MENU_H - 1.0, width, MENU_H), rgba(BORDER, 0.7));
    for &(m, b) in &r.menu {
        let on = lit(Hit::Menu(m)) || st.menu_open == Some(m);
        if on {
            p.fill_round(b, 5.0, rgba(CARD_HOVER, 1.0));
        }
        centered(p, g, &menu::plain(m.title()), &f.body, b, rgba(if on { TEXT } else { MUTED }, 1.0));
    }

    // Activity bar.
    p.fill(rect(0.0, MENU_H, ACTIVITY_W, height - STATUS_H), rgba(ACTIVITY, 1.0));
    p.fill(rect(ACTIVITY_W - 1.0, MENU_H, ACTIVITY_W, height - STATUS_H), rgba(BORDER, 0.6));
    for &(panel, b) in &r.activity {
        let active = r.sidebar.is_some() && st.panel == panel;
        if active {
            p.fill(rect(b.left, b.top + 8.0, b.left + 2.0, b.bottom - 8.0), rgba(ACCENT, 1.0));
        }
        let icon = match panel {
            Panel::Explorer => ICON_FOLDER,
            Panel::Study => ICON_STUDY,
            Panel::Database => ICON_DATABASE,
        };
        let color = if active || lit(Hit::Activity(panel)) { TEXT } else { FAINT };
        p.text(icon, &f.icons_big, b, rgba(color, 1.0));
    }

    if let Some(side) = r.sidebar {
        paint_sidebar(p, g, st, side);
    }
    if let Some(sp) = r.splitter {
        let x = f32::midpoint(sp.left, sp.right);
        let strong = st.dragging_splitter || lit(Hit::Splitter);
        p.fill(
            rect(x - if strong { 1.0 } else { 0.5 }, sp.top, x + if strong { 1.0 } else { 0.5 }, sp.bottom),
            rgba(if strong { ACCENT } else { BORDER }, 1.0),
        );
    }
    // The editor draws its own border; its splitter only lights up when grabbed or pointed at.
    if let Some(sp) = r.editor_splitter
        && (st.dragging_editor_splitter || lit(Hit::EditorSplitter))
    {
        let x = f32::midpoint(sp.left, sp.right);
        p.fill(rect(x - 1.0, sp.top, x + 1.0, sp.bottom), rgba(ACCENT, 1.0));
    }

    if st.tabs.is_empty() {
        paint_start(p, g, st);
    } else {
        paint_tabs(p, g, st);
    }

    // Status bar.
    let sb = r.status;
    p.fill(sb, rgba(PANEL, 1.0));
    p.fill(rect(0.0, sb.top, width, sb.top + 1.0), rgba(BORDER, 1.0));
    p.text(st.status_left, &f.small, rect(12.0, sb.top, width * 0.72, sb.bottom), rgba(FAINT, 1.0));
    p.text(st.status_right, &f.small_right, rect(width * 0.5, sb.top, width - 12.0, sb.bottom), rgba(FAINT, 1.0));

    // Help for icon buttons, on top of everything.
    if let Some(text) = st.hover.and_then(tooltip)
        && st.menu_open.is_none()
    {
        let w = g.measure(text, &f.small) + 16.0;
        let (mx, my) = st.mouse;
        let x = (mx + 12.0).min(width - w - 6.0);
        let y = if my + 44.0 > height { my - 30.0 } else { my + 20.0 };
        let b = rect(x, y, x + w, y + 22.0);
        p.fill_round(b, 5.0, rgba(TOOLTIP, 1.0));
        p.stroke_round(rect(b.left + 0.5, b.top + 0.5, b.right - 0.5, b.bottom - 0.5), 5.0, rgba(BORDER, 1.0), 1.0);
        p.text(text, &f.small_center, b, rgba(TEXT, 1.0));
    }
}

/// Display name of a race.
pub(crate) fn race_name(r: Race) -> &'static str {
    match r {
        Race::Zerg => "Zerg",
        Race::Terran => "Terran",
        Race::Protoss => "Protoss",
        Race::Other(_) => "?",
    }
}

/// A race shown by its worker's icon (Probe, SCV, Drone), centred on a point.
/// Falls back to its name when there is no icon.
pub(crate) fn race_icon(p: &Painter, g: &Gfx, race: Race, color: u32, (cx, cy): (f32, f32), size: f32, alpha: f32) {
    let worker = replay::build_order::Item::Unit(replay::data::worker(race));
    let h = size / 2.0;
    let r = rect(cx - h, cy - h, cx + h, cy + h);
    let (ox, oy) = p.origin();
    RACE_ICONS.with_borrow_mut(|v| v.push((rect(r.left + ox, r.top + oy, r.right + ox, r.bottom + oy), race)));
    if matches!(race, Race::Other(_)) || !(p.sprite(worker, r, color, alpha) || p.icon(worker, r, alpha)) {
        crate::ui::view::centered(p, g, race_name(race), &g.fonts.small, rect(cx - 30.0, cy - h, cx + 30.0, cy + h), rgba(MUTED, alpha));
    }
}

thread_local! {
    /// Race icons drawn this frame (window coordinates), for their tooltip.
    static RACE_ICONS: std::cell::RefCell<Vec<(D2D_RECT_F, Race)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The race icon the pointer was on at the last frame.
    static RACE_HOVER: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// Forgets the race icons drawn so far (a new frame, or a dialog over them).
pub(crate) fn clear_race_icons() {
    RACE_ICONS.with_borrow_mut(Vec::clear);
}

/// A race icon drawn this frame.
#[derive(Clone, Copy)]
struct RaceIcon {
    /// Its place among the frame's race icons.
    index: usize,
    rect: D2D_RECT_F,
    race: Race,
}

fn race_icon_at((x, y): (f32, f32)) -> Option<RaceIcon> {
    RACE_ICONS.with_borrow(|v| {
        v.iter()
            .enumerate()
            .rev()
            .find(|(_, (r, _))| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
            .map(|(index, &(rect, race))| RaceIcon { index, rect, race })
    })
}

/// Whether the pointer moved on or off a race icon (the frame must be redrawn).
pub(crate) fn race_hover_changed(mouse: (f32, f32)) -> bool {
    let now = race_icon_at(mouse).map(|h| h.index);
    RACE_HOVER.replace(now) != now
}

/// Every race icon names its race when pointed at: drawn last, over all.
pub(crate) fn paint_race_tip(p: &Painter, g: &Gfx, mouse: (f32, f32)) {
    let hit = race_icon_at(mouse);
    RACE_HOVER.set(hit.map(|h| h.index));
    if let Some(RaceIcon { rect: r, race, .. }) = hit {
        race_tip(p, g, race, (f32::midpoint(r.left, r.right), r.bottom + 4.0));
    }
}

/// The race's name in a small tooltip under a point.
pub(crate) fn race_tip(p: &Painter, g: &Gfx, race: Race, (cx, top): (f32, f32)) {
    let text = race_name(race);
    let w = g.measure(text, &g.fonts.small) + 14.0;
    let r = rect(cx - w / 2.0, top, cx + w / 2.0, top + 20.0);
    p.fill_round(r, 4.0, rgba(PANEL, 0.98));
    p.stroke_round(r, 4.0, rgba(BORDER, 1.0), 1.0);
    crate::ui::view::centered(p, g, text, &g.fonts.small, r, rgba(TEXT, 1.0));
}

/// Document tabs.
fn paint_tabs(p: &Painter, g: &Gfx, st: &State) {
    let f = &g.fonts;
    let r = st.rects;
    let d = r.doc;
    p.fill(rect(d.left, d.top, d.right, d.top + TABS_H), rgba(PANEL, 1.0));
    p.fill(rect(d.left, d.top + TABS_H - 1.0, d.right, d.top + TABS_H), rgba(BORDER, 1.0));
    for (i, ((tab, close), info)) in r.tabs.iter().zip(st.tabs).enumerate() {
        let active = i == st.active_tab;
        let hovered = matches!(st.hover, Some(Hit::Tab(k) | Hit::TabClose(k)) if k == i);
        let bg = if active {
            BG
        } else if hovered {
            CARD_HOVER
        } else {
            PANEL
        };
        p.fill(rect(tab.left, tab.top, tab.right, tab.bottom - if active { 0.0 } else { 1.0 }), rgba(bg, 1.0));
        if active {
            p.fill(rect(tab.left, tab.top, tab.right, tab.top + 2.0), rgba(ACCENT, 1.0));
        }
        p.fill(rect(tab.right - 1.0, tab.top + 6.0, tab.right, tab.bottom - 6.0), rgba(BORDER, 0.8));
        let (icon, color) = kind_icon(info.kind, false);
        p.text(icon, &f.icons, rect(tab.left + 8.0, tab.top, tab.left + 28.0, tab.bottom), rgba(color, 1.0));
        p.text(
            &info.title,
            &f.body,
            rect(tab.left + 32.0, tab.top, close.left - 4.0, tab.bottom),
            rgba(if active { TEXT } else { MUTED }, 1.0),
        );
        // The close button shows on the active tab and
        // on the one under the pointer.
        if active || hovered {
            let on = st.hover == Some(Hit::TabClose(i));
            if on {
                p.fill_round(*close, 4.0, rgba(CARD_HOVER, 1.0));
            }
            p.text(ICON_CLOSE, &f.icons, *close, rgba(if on { TEXT } else { MUTED }, 1.0));
        }
    }
}
