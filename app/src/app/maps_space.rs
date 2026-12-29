//! The Maps space: going over the maps, opening one, choosing its distances and downloading its file.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Mutex, PoisonError};

use maps::{KnownMap, MapId, Terrain};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_0, VK_ADD, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_NEXT, VK_NUMPAD0, VK_OEM_MINUS, VK_OEM_PLUS, VK_PRIOR,
    VK_RETURN, VK_RIGHT, VK_SUBTRACT, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::document::scene;
use crate::i18n::fill;
use crate::platform::{clipboard, net};
use crate::settings::{self, Panel};
use crate::strings as s;
use crate::ui::editor::Overview;
use crate::ui::explorer::Kind;
use crate::ui::layout;
use crate::ui::map_view::{self, Face, Layer};
use crate::ui::maps::{self as space, Hit, Main, Move, Step, Tab};
use crate::ui::players;

use super::map::MAP_ZOOM_STEP;
use super::{App, Deferred, Doc, Drag, Focus, contains, files};

/// Posted to the window when the download of a map ends.
pub(crate) const WM_MAP_DOWNLOADED: u32 = WM_APP + 3;

/// Pixels a notch of the wheel moves the maps and what is told of one.
const WHEEL_STEP: f32 = 3.0 * space::ROW_H;
/// Maps a page of the keyboard goes over in the table.
const PAGE: isize = 10;

/// Why a map could not be downloaded.
enum DownloadError {
    /// The server could not be reached, or refused.
    Net(net::Error),
    /// What arrived is not that map.
    WrongFile,
    /// The file could not be written.
    Io(std::io::Error),
}

/// Result of the last download, read when [`WM_MAP_DOWNLOADED`] arrives: the file written.
static DOWNLOAD: Mutex<Option<Result<PathBuf, DownloadError>>> = Mutex::new(None);

impl App {
    /// Whether the maps found or one of them are in the place of the documents.
    fn maps_shown(&self) -> bool {
        self.settings.panel == Panel::Maps && self.maps.main != Main::Documents
    }

    /// Whether the Maps or the Players space is in the place of the documents.
    pub(crate) fn card_shown(&self) -> bool {
        self.maps_shown() || self.players_shown()
    }

    /// Takes the spaces away without laying anything out.
    pub(crate) fn close_cards(&mut self) {
        self.maps.main = Main::Documents;
        self.players.hide();
    }

    /// Brings the documents back.
    pub(super) fn hide_card(&mut self) {
        if self.maps.main != Main::Documents || self.players.main != players::Main::Documents {
            self.close_cards();
            self.relayout();
        }
    }

    /// Gets the space ready and shows it.
    pub(super) fn open_maps(&mut self) {
        self.maps.open(&self.settings.maps_seen);
        self.art.want_small(self.hwnd);
    }

    /// Places the parts of the space.
    pub(super) fn layout_maps(&mut self) {
        if self.settings.panel != Panel::Maps {
            self.maps_rects = space::Rects::default();
            return;
        }
        let area = self.maps_shown().then_some(self.shell.viewer);
        self.maps_rects = space::layout(&self.gfx, &mut self.maps, self.shell.filters, area, self.distances);
        if let Some(sheet) = self.maps.sheet() {
            let terrain = &sheet.scene.terrain;
            self.art.want(self.hwnd, terrain, terrain.neutrals().iter().map(|n| n.kind));
        }
    }

    /// What is under the pointer in the space.
    pub(super) fn maps_hit(&self) -> Option<Hit> {
        let (x, y) = self.mouse;
        if self.settings.panel != Panel::Maps || self.shell.splitter.is_some_and(|s| contains(&s, x, y)) {
            return None;
        }
        space::hit(&self.gfx, &self.maps, &self.maps_rects, self.distances, x, y)
    }

    pub(super) fn maps_click(&mut self, hit: Hit) -> Option<Deferred> {
        self.search_focused = false;
        self.focus = Focus::Tree;
        self.maps.has_turned = false;
        match hit {
            Hit::Players(_) | Hit::Ladder(_) | Hit::Tileset(_) => self.maps.choose_filter(hit),
            Hit::Seen(row) => self.open_sheet(self.maps.seen_at(row)?),
            Hit::Sort(order) => self.maps.sort(order),
            Hit::ShowAs(view) => self.maps.show_as(view),
            Hit::Map(entry) => self.open_sheet(entry),
            Hit::Scrollbar => self.maps_scrollbar()?,
            Hit::Back => self.show_maps(),
            Hit::Go(step) => self.go_to_map(step),
            Hit::OpenTab => self.open_in_tab(),
            Hit::Download if self.maps.downloading => {}
            Hit::Download => return Some(Deferred::MapSaveDialog(maps_folder(), self.maps.opened()?.file()?.name.clone())),
            Hit::CopyLink => {
                clipboard::set_text(&self.maps.opened()?.file()?.url());
                self.set_notice(s::tr().maps_link_copied.to_owned());
            }
            Hit::Tab(tab) => {
                self.maps.tab = tab;
                self.maps.set_scroll(0.0);
            }
            Hit::OnMap(hit) => self.sheet_click(hit),
            Hit::Rest => {}
        }
        self.relayout();
        None
    }

    // --- The open map -----------------------------------------------------------------

    /// Opens a map in the space.
    fn open_sheet(&mut self, entry: usize) {
        let Some(chosen) = self.maps.entry(entry) else { return };
        let doc = known_map(chosen.map, chosen.name.clone());
        let Some(scene) = scene::of(&doc, &self.editor.map, &[]) else { return };
        self.maps.show_sheet(entry, scene);
        self.settings.maps_seen = self.maps.seen_ids();
        self.settings.save();
        self.relayout();
    }

    /// Goes back to the maps found, where they were.
    fn show_maps(&mut self) {
        self.maps.show_list();
        self.relayout();
    }

    /// Opens the map before or after the one open.
    fn go_to_map(&mut self, step: Step) {
        if let Some(entry) = self.maps.beside(step.by()) {
            self.open_sheet(entry);
            // The button is still under the pointer.
            self.maps.has_turned = false;
        }
    }

    /// Leaves the open map in a tab, without a file, with its distances if they are shown here.
    fn open_in_tab(&mut self) {
        let Some(entry) = self.maps.opened() else { return };
        let (map, name) = (entry.map, entry.name.clone());
        if self.maps.tab == Tab::Distances {
            self.map_layers.show(Layer::Distances);
        } else {
            self.map_layers.hide(Layer::Distances);
        }
        let is_it = |d: &Doc| {
            d.path.as_os_str().is_empty() && d.overview.as_ref().is_some_and(|o| d.kind == Kind::Map && o.terrain().id() == map.id)
        };
        if let Some(open) = self.docs.iter().position(is_it) {
            self.activate(open);
            self.hide_card();
            return;
        }
        self.save_view_state();
        self.commit_field();
        self.docs.push(known_map(map, name));
        self.active = self.docs.len() - 1;
        self.load_view_state();
        self.focus = Focus::Viewer;
        self.close_cards();
        self.relayout();
    }

    fn sheet_click(&mut self, hit: map_view::Hit) {
        match hit {
            map_view::Hit::Distance(control) => {
                if let Some(sheet) = self.maps.sheet() {
                    self.distances.pick(control, &sheet.scene);
                }
            }
            map_view::Hit::ZoomIn => self.zoom_sheet_at_middle(MAP_ZOOM_STEP),
            map_view::Hit::ZoomOut => self.zoom_sheet_at_middle(1.0 / MAP_ZOOM_STEP),
            map_view::Hit::Fit => self.fit_sheet(),
            map_view::Hit::Layer(Layer::Grid) => self.maps.has_grid = !self.maps.has_grid,
            map_view::Hit::Canvas => self.start_drag(Drag::MapsPan(self.mouse)),
            _ => {}
        }
    }

    /// A place of the open map becomes the one the trips leave from.
    pub(super) fn maps_right_click(&mut self) {
        if let (Some(Hit::OnMap(map_view::Hit::Distance(control))), Some(sheet)) = (self.maps_hover, self.maps.sheet()) {
            self.distances.pick_origin(control, &sheet.scene);
            self.relayout();
        }
    }

    /// The pointer moved with the open map held.
    pub(super) fn pan_sheet(&mut self, last: (f32, f32)) {
        let (dx, dy) = (self.mouse.0 - last.0, self.mouse.1 - last.1);
        self.drag = Some(Drag::MapsPan(self.mouse));
        if let (Some(canvas), Some(sheet)) = (self.maps_rects.canvas(), self.maps.sheet_mut()) {
            sheet.state.camera.drag(dx, dy, canvas, &sheet.scene.terrain);
        }
        self.invalidate();
    }

    fn zoom_sheet(&mut self, factor: f32, at: (f32, f32)) {
        if let (Some(canvas), Some(sheet)) = (self.maps_rects.canvas(), self.maps.sheet_mut()) {
            sheet.state.camera.zoom_by(factor, at, canvas, &sheet.scene.terrain);
        }
        self.update_hover();
        self.invalidate();
    }

    fn zoom_sheet_at_middle(&mut self, factor: f32) {
        if let Some(c) = self.maps_rects.canvas() {
            self.zoom_sheet(factor, (f32::midpoint(c.left, c.right), f32::midpoint(c.top, c.bottom)));
        }
    }

    fn fit_sheet(&mut self) {
        if let Some(sheet) = self.maps.sheet_mut() {
            sheet.state.camera.fit();
        }
        self.invalidate();
    }

    /// Downloads the file of the open map to `path`, on a background thread; [`WM_MAP_DOWNLOADED`] reports
    /// the end.
    pub(crate) fn download_map(&mut self, path: PathBuf) {
        let Some((map, url)) = self.maps.opened().and_then(|e| Some((e.map.id, e.file()?.url()))) else { return };
        self.maps.downloading = true;
        self.invalidate();
        let window = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            let result = fetch(&url, map, &path).map(|()| path);
            *DOWNLOAD.lock().unwrap_or_else(PoisonError::into_inner) = Some(result);
            // SAFETY: posting a message has no memory requirements; a closed window just drops it.
            unsafe {
                let _ = PostMessageW(Some(HWND(window as *mut _)), WM_MAP_DOWNLOADED, WPARAM(0), LPARAM(0));
            }
        });
    }

    /// The download of a map ended.
    pub(crate) fn map_downloaded(&mut self) -> Option<Deferred> {
        self.maps.downloading = false;
        self.invalidate();
        let t = s::tr();
        let reason = match DOWNLOAD.lock().unwrap_or_else(PoisonError::into_inner).take()? {
            Ok(path) => {
                self.set_notice(fill(t.maps_downloaded, &[&path.display()]));
                return None;
            }
            Err(DownloadError::Net(e)) => e.to_string(),
            Err(DownloadError::WrongFile) => t.maps_wrong_file.to_owned(),
            Err(DownloadError::Io(e)) => e.to_string(),
        };
        Some(Deferred::Message(t.maps_download_title.to_owned(), fill(t.maps_download_error, &[&reason])))
    }

    // --- The wheel, the scroll bar and the keyboard -----------------------------------

    fn scroll_maps(&mut self, to: f32) {
        self.maps.set_scroll(to);
        self.layout_maps();
        self.update_hover();
        self.invalidate();
    }

    fn maps_scrollbar(&mut self) -> Option<()> {
        let thumb = space::thumb(&self.maps, &self.maps_rects)?;
        let (y, scroll) = (self.mouse.1, self.maps.scroll());
        if y >= thumb.top && y <= thumb.bottom {
            self.start_drag(Drag::MapsThumb(y, scroll));
        } else {
            let page = self.maps_page();
            self.scroll_maps(scroll + if y < thumb.top { -page } else { page });
        }
        Some(())
    }

    /// What Page Up and Page Down scroll.
    fn maps_page(&self) -> f32 {
        let window = self.maps_rects.window();
        (window.bottom - window.top) * 0.9
    }

    /// The scroll bar's thumb was dragged from `y0`, where the scroll was `from`.
    pub(super) fn drag_maps(&mut self, y0: f32, from: f32) {
        self.scroll_maps(space::dragged(&self.maps, &self.maps_rects, from, self.mouse.1 - y0));
    }

    /// The wheel over the space. Returns whether it was over it.
    pub(super) fn maps_wheel(&mut self, notches: f32) -> bool {
        let (x, y) = self.mouse;
        if self.settings.panel != Panel::Maps {
            return false;
        }
        if self.maps_rects.is_on_canvas(x, y) {
            self.zoom_sheet(MAP_ZOOM_STEP.powf(notches), self.mouse);
        } else if self.maps_rects.is_on_main(x, y) {
            self.scroll_maps(self.maps.scroll() - notches * WHEEL_STEP);
        } else if self.maps_rects.is_on_side(x, y) {
            self.maps.side_scroll -= notches * WHEEL_STEP;
            self.scroll_maps(self.maps.scroll());
        } else {
            return false;
        }
        true
    }

    /// Goes to the first map found, from the search box.
    pub(super) fn mark_first_map(&mut self) {
        self.search_focused = false;
        self.focus = Focus::Tree;
        self.mark_map(Move::First);
    }

    /// Moves the mark of the keyboard over the maps found, and brings it into sight.
    fn mark_map(&mut self, to: Move) {
        if let Some(entry) = self.maps.moved(to, &self.maps_rects) {
            self.maps.mark(entry);
            self.scroll_maps(self.maps.scroll_to(entry, &self.maps_rects));
        }
    }

    /// Keys of the space. Returns whether the key was used: no key goes to the document behind it.
    pub(super) fn maps_key(&mut self, key: VIRTUAL_KEY) -> bool {
        if !self.maps_shown() {
            return false;
        }
        self.focus = Focus::Tree;
        if self.maps.main == Main::Sheet {
            self.sheet_key(key);
            return true;
        }
        match key {
            VK_LEFT => self.mark_map(Move::By(-1)),
            VK_RIGHT => self.mark_map(Move::By(1)),
            VK_UP => self.mark_map(Move::Row { down: false }),
            VK_DOWN => self.mark_map(Move::Row { down: true }),
            VK_PRIOR => self.mark_map(Move::By(-PAGE)),
            VK_NEXT => self.mark_map(Move::By(PAGE)),
            VK_HOME => self.mark_map(Move::First),
            VK_END => self.mark_map(Move::Last),
            VK_RETURN => {
                if let Some(entry) = self.maps.marked() {
                    self.open_sheet(entry);
                }
            }
            VK_ESCAPE if !self.docs.is_empty() => {
                self.focus = Focus::Viewer;
                self.hide_card();
            }
            _ => {}
        }
        true
    }

    /// Keys with a map open.
    fn sheet_key(&mut self, key: VIRTUAL_KEY) {
        match key {
            VK_LEFT => self.go_to_map(Step::Previous),
            VK_RIGHT => self.go_to_map(Step::Next),
            VK_ESCAPE => self.show_maps(),
            VK_OEM_PLUS | VK_ADD => self.zoom_sheet_at_middle(MAP_ZOOM_STEP),
            VK_OEM_MINUS | VK_SUBTRACT => self.zoom_sheet_at_middle(1.0 / MAP_ZOOM_STEP),
            VK_0 | VK_NUMPAD0 => self.fit_sheet(),
            VK_UP => self.scroll_maps(self.maps.scroll() - space::ROW_H),
            VK_DOWN => self.scroll_maps(self.maps.scroll() + space::ROW_H),
            VK_PRIOR => self.scroll_maps(self.maps.scroll() - self.maps_page()),
            VK_NEXT => self.scroll_maps(self.maps.scroll() + self.maps_page()),
            _ => {}
        }
    }
}

/// A known map in a document, without a file.
fn known_map(map: &'static KnownMap, name: String) -> Doc {
    let terrain = Terrain::of_known(map);
    let game = files::empty_game(&terrain, name.clone());
    let ordinals = layout::ordinals(&game);
    let mut doc = Doc::new(Kind::Map, game, None, PathBuf::new(), name, String::new(), ordinals);
    doc.overview = Some(Rc::new(Overview::of_map(terrain)));
    doc.map_state.face = Face::Map;
    doc
}

/// Downloads a map and writes it, once it is known to be the one asked for.
fn fetch(url: &str, map: MapId, path: &Path) -> Result<(), DownloadError> {
    let bytes = net::get(url, "*/*").map_err(DownloadError::Net)?;
    if !space::is_map(&bytes, map) {
        return Err(DownloadError::WrongFile);
    }
    std::fs::write(path, bytes).map_err(DownloadError::Io)
}

/// Where the maps go: the game's own folder of maps, when there is one.
fn maps_folder() -> PathBuf {
    let game = settings::default_replays_dir().parent().map(Path::to_path_buf).filter(|dir| dir.is_dir());
    game.unwrap_or_else(|| settings::library_dir().join("Maps"))
}
