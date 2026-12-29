//! Opening, closing and saving documents, and the details of files.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

use windows::Win32::UI::WindowsAndMessaging::SetWindowTextW;
use windows::core::HSTRING;

use crate::document::places;
use crate::document::saving::keep_positions;
use crate::document::source::{self, Places};
use crate::platform::launch;
use crate::settings::{self, Panel};
use crate::strings as s;
use crate::ui::editor::{MapChoice, Overview, map_title};
use crate::ui::explorer::Kind;
use crate::ui::layout::{self, Options};
use crate::ui::map_view::{Face, Layer};
use crate::ui::shell::{self, Details};
use crate::ui::view;
use buildorder::bo::{self, BoFile};
use maps::MapFile;
use replay::build_order::BuildOrder;
use replay::container::Format;
use replay::header::Header;

use super::{App, Doc, Focus, credit_line, explorer_roots, matchup_of};

impl App {
    /// Opens a file from disk in a new tab (or shows its tab if it is already
    /// open), or reports the error.
    pub(crate) fn open(&mut self, path: &str) {
        // Absolute, so the recent files list and the tabs work from anywhere.
        let path = std::path::absolute(path).unwrap_or_else(|_| PathBuf::from(path));
        self.hide_card();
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
            let r = if kind == Kind::Map {
                read_map(&bytes, &file_name).map(|(bo, overview)| (bo, None, None, Some(Rc::new(overview)))).map_err(s::map_error)
            } else if kind == Kind::BuildOrder {
                read_bo(&bytes)
                    .map(|mut f| {
                        let places = Places { beside: path.parent(), recent: &self.settings.recent, replays: &self.settings.replays_dir() };
                        source::restore_positions(&mut f, &places);
                        (f.to_build_order(), Some(f), None, None)
                    })
                    .map_err(|e| s::bo_error(&e))
            } else {
                // The map's times are a help: a replay that reads but whose map does not is still shown.
                let sections = replay::container::read_sections(&bytes).ok();
                let map = sections.as_ref().and_then(|s| maps::Game::from_sections(s, maps::Table::builtin()).ok().flatten());
                let overview = sections.as_ref().and_then(Overview::of_replay).map(Rc::new);
                replay::parse(&bytes).map(|bo| (bo, None, map, overview)).map_err(|e| s::parse_error(&e))
            };
            elapsed = t.elapsed().as_secs_f64() * 1000.0;
            r
        });
        match result {
            Ok((bo, file, map, overview)) => {
                self.parse_ms = Some(elapsed);
                self.error = None;
                self.settings.add_recent(&path);
                self.settings.save();
                let location = path.parent().map_or(String::new(), |p| p.display().to_string());
                let ordinals = layout::ordinals(&bo);
                self.save_view_state();
                self.commit_field();
                let mut doc = Doc::new(kind, bo, file, path.clone(), file_name, location, ordinals);
                doc.map = map;
                doc.overview = overview;
                if kind == Kind::Map {
                    // Its distances are what there is to see.
                    doc.map_state.face = Face::Map;
                    self.map_layers.show(Layer::Distances);
                }
                self.docs.push(doc);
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
    pub(crate) fn save_view_state(&mut self) {
        let (scroll, visible) = (self.scroll_target, self.options.visible);
        if let Some(d) = self.docs.get_mut(self.active) {
            d.scroll = scroll;
            d.visible = visible;
        }
    }

    /// Brings back the active tab's scroll and visible players.
    pub(crate) fn load_view_state(&mut self) {
        self.close_cards();
        let (scroll, visible) = self.doc().map_or((0.0, [true; 8]), |d| (d.scroll, d.visible));
        self.scroll = scroll;
        self.scroll_target = scroll;
        self.options.visible = visible;
        self.frames = 0;
        self.editor.end();
        self.editor.scroll = 0.0;
        // The map chosen goes on to the next build order, unless that one has its own tiles.
        if self.bo_doc().and_then(|d| d.file.as_ref()?.tile_map()).is_some() {
            self.editor.map = MapChoice::default();
        }
        self.set_title();
    }

    /// Window title: the active document's name.
    pub(crate) fn set_title(&self) {
        let title = self.doc().map_or(s::APP_NAME.to_owned(), |d| s::window_title(&d.tab_title()));
        // SAFETY: `self.hwnd` is our window.
        unsafe {
            let _ = SetWindowTextW(self.hwnd, &HSTRING::from(title));
        }
    }

    /// Shows a tab.
    pub(crate) fn activate(&mut self, i: usize) {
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
    pub(crate) fn close_tab(&mut self, i: usize) {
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
    pub(crate) fn close(&mut self) {
        self.close_tab(self.active);
    }

    /// Recomputes the details of the file selected in the side bar.
    pub(crate) fn update_details(&mut self) {
        if self.settings.panel != Panel::Explorer {
            self.details = self.list_details();
            return;
        }
        self.details = self.explorer.selection().and_then(|n| {
            let name = n.name.clone();
            match n.kind {
                Kind::Folder => Some(Details::Folder { name, count: self.explorer.selected.map_or(0, |i| self.explorer.child_count(i)) }),
                k => Self::file_details(&n.path, k, name),
            }
        });
    }

    /// Details of a replay, build order or study file.
    pub(crate) fn file_details(path: &Path, kind: Kind, name: String) -> Option<Details> {
        Some(match kind {
            Kind::Folder => return None,
            Kind::Map => match std::fs::read(path).map_err(|e| s::read_error(&e)).and_then(|b| MapFile::read(&b).map_err(s::map_error)) {
                Ok(map) => {
                    let known = maps::Table::builtin().map(map.terrain.id());
                    Details::Map {
                        name,
                        lines: vec![
                            known.map_or(map.title, map_title),
                            s::map_summary(&map.terrain),
                            if known.is_some() { s::tr().map_file_measured } else { s::tr().map_file_unmeasured }.to_owned(),
                        ],
                    }
                }
                Err(message) => Details::Error { name, message },
            },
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
            Kind::BuildOrder => match std::fs::read(path)
                .map_err(|e| s::read_error(&e))
                .and_then(|b| read_bo(&b).map_err(|e| s::bo_error(&e)))
            {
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
                        players: vec![view::PlayerLabel::of(&bo, 0)],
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
                            date: s::local_date(u64::from(bo.header.start_time)),
                            players: (0..bo.players.len()).map(|i| view::PlayerLabel::of(&bo, i)).collect(),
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
    pub(crate) fn save_suggestion(&self, player: usize) -> Option<(PathBuf, String)> {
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
    pub(crate) fn save_bo(&mut self, player: usize, path: &Path) {
        let Some(d) = self.doc() else { return };
        let file = match &d.file {
            Some(f) => f.clone(),
            None if player < d.bo.players.len() => {
                let mut file = BoFile::from_replay(&d.bo, player, &d.file_name);
                places::fill(&mut file, &d.bo, player, d.map.as_ref());
                keep_positions(&mut file, d, player, None);
                file
            }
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

    /// Opens the print view of the active document: the steps the viewer
    /// shows (same filters), each chosen player's, then the variations.
    /// `o` is the viewer's options with the players and the range chosen
    /// in the print dialog.
    pub(crate) fn print_doc(&mut self, o: &Options, variations: bool) {
        use crate::ui::print::{Row, Section};
        let Some(d) = self.docs.get(self.active) else { return };
        let rows_of = |events: &[replay::build_order::Event], race: replay::header::Race, from: usize, numbers: &[u32]| -> Vec<Row> {
            let worker = replay::data::worker(race);
            let cards = o.cards_of(events, worker);
            events
                .iter()
                .enumerate()
                .skip(from)
                .filter(|(i, e)| cards[*i] > 0 && o.shows(e, worker))
                .map(|(i, e)| Row {
                    number: numbers.get(i).copied().unwrap_or(0),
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
            let rows = rows_of(&p.events, p.player.race, 0, self.numbers.get(i).map_or(&[], Vec::as_slice));
            sections.push(Section { title, note: String::new(), rows });
        }
        // The main line's variations, when asked for and its own player is chosen.
        if let Some(f) = d.file.as_ref().filter(|_| variations && own_chosen && d.variation.is_none()) {
            for v in &f.variations {
                let bo = f.to_build_order_with(Some(&v.id), &|_| None, s::tr().var_word);
                let Some((p, numbers)) = bo.players.iter().zip(self.options.numbers(&bo)).find(|(p, _)| !p.reference) else { continue };
                let from = f.shared_steps(&v.id);
                let title = if v.name.is_empty() { v.id.clone() } else { format!("{} · {}", v.id, v.name) };
                sections.push(Section { title, note: v.trigger.clone(), rows: rows_of(&p.events, p.player.race, from, &numbers) });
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
        if std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&path, html)).is_err() {
            self.set_notice(s::tr().print_failed.to_owned());
            return;
        }
        launch::open_url(&path.to_string_lossy());
    }
}

/// Reads a map file: its map, and a game without players to stand in the tab.
fn read_map(bytes: &[u8], file_name: &str) -> Result<(BuildOrder, Overview), maps::map_file::Error> {
    let map = MapFile::read(bytes)?;
    let stem = Path::new(file_name).file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned());
    let name = if map.title.is_empty() { stem } else { map.title };
    Ok((empty_game(&map.terrain, name), Overview::of_map(map.terrain)))
}

/// A game without players on a map, to stand in the tab of the map alone.
pub(super) fn empty_game(terrain: &maps::Terrain, map_name: String) -> BuildOrder {
    let header = Header {
        engine: 1,
        frames: 0,
        start_time: 0,
        title: String::new(),
        map_width: terrain.width(),
        map_height: terrain.height(),
        speed: 6,
        game_type: 0,
        sub_type: 0,
        host: String::new(),
        map_name,
        players: Vec::new(),
    };
    BuildOrder { format: Format::Scr121, header, players: Vec::new(), skipped_blocks: 0, truncated: false }
}

/// Reads a `.bo` file from its bytes.
pub(super) fn read_bo(bytes: &[u8]) -> Result<BoFile, buildorder::bo::Error> {
    BoFile::parse(&String::from_utf8_lossy(bytes))
}
