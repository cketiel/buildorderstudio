//! What the Study and Database panels do: opening, creating and changing
//! studies, the databases, downloading the official one and suggesting build
//! orders for it. The data and the rows live in `library`.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use replay::header::Race;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::app::{App, Deferred, Focus};
use crate::platform::{clipboard, launch};
use crate::services::library::{self, RowKind, Target};
use crate::services::official;
use crate::settings::{self, Panel};
use crate::strings as s;
use crate::ui::explorer::Kind;
use crate::ui::shell::Details;

/// Posted to the window when a download of the official database ends.
pub(crate) const WM_DOWNLOADED: u32 = WM_APP + 1;

/// How a download that went well ended.
enum Downloaded {
    /// The database installed is the latest one.
    UpToDate,
    /// This version was installed.
    Installed(String),
}

/// Result of the last download, read when [`WM_DOWNLOADED`] arrives.
static DOWNLOAD: Mutex<Option<Result<Downloaded, official::Error>>> = Mutex::new(None);

impl App {
    /// Rows, scroll and length of the list the side bar shows.
    pub(crate) fn list_metrics(&self) -> (usize, f32) {
        match self.settings.panel {
            Panel::Explorer => (self.explorer.rows.len(), self.explorer.scroll),
            _ => (self.library.rows.len(), self.library.scroll),
        }
    }

    /// Rebuilds the rows of the Study or Database panel.
    pub(crate) fn rebuild_list(&mut self) {
        self.library.rebuild(self.settings.panel);
        let view_h = self.shell.tree.bottom - self.shell.tree.top;
        self.library.clamp_scroll(view_h);
    }

    /// Opens a study (`.bos`, or `.bosz` imported first) in the Study panel.
    pub(crate) fn open_study(&mut self, path: &Path) {
        match self.library.open_study(path) {
            Ok(p) => {
                self.settings.study = Some(p.clone());
                self.settings.add_recent(&p);
                self.settings.save();
                self.library.selected = None;
                self.library.scroll = 0.0;
                self.show_panel(Panel::Study);
                self.set_notice(s::study_opened(&p.file_stem().unwrap_or_default().to_string_lossy()));
            }
            Err(e) => self.set_notice(e.to_string()),
        }
        self.refresh_explorer();
    }

    pub(crate) fn new_study(&mut self, path: &Path, race: Option<Race>) {
        match self.library.new_study(path, race) {
            Ok(()) => {
                self.settings.study = Some(path.to_owned());
                self.settings.add_recent(path);
                self.settings.save();
                self.library.selected = None;
                self.show_panel(Panel::Study);
                self.set_notice(s::saved(&path.file_name().unwrap_or_default().to_string_lossy()));
            }
            Err(e) => self.set_notice(e.to_string()),
        }
        self.refresh_explorer();
    }

    pub(crate) fn close_study(&mut self) {
        self.library.close_study();
        self.settings.study = None;
        self.settings.save();
        self.after_list_change();
    }

    /// Adds a build order file to the open study.
    pub(crate) fn add_file_to_study(&mut self, file: &Path) {
        if self.library.study.is_none() {
            self.set_notice(s::tr().study_none_open.into());
            return;
        }
        let target = self.study_target.take().filter(|f| !f.is_empty());
        match self.library.add_to_study_in(file, target.as_deref()) {
            Ok(folder) => {
                let name = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                self.set_notice(s::added_to_study(&name, &folder));
                self.show_panel(Panel::Study);
            }
            Err(e) => self.set_notice(e.to_string()),
        }
        self.after_list_change();
    }

    /// Study → Add: what to add, in a menu next to the button.
    pub(crate) fn study_add(&mut self) -> Option<Deferred> {
        if self.library.study.is_none() {
            self.set_notice(s::tr().study_none_open.into());
            return None;
        }
        Some(Deferred::Menu(crate::ui::menu::Menu::StudyAdd))
    }

    /// Adds the active build order to the study, or asks for one.
    #[expect(dead_code, reason = "the study's Add button is off until the collaborators' work returns")]
    pub(crate) fn study_add_active(&mut self) -> Option<Deferred> {
        match self.doc() {
            Some(d) if d.kind == Kind::BuildOrder && !d.path.as_os_str().is_empty() && !d.dirty => {
                let p = d.path.clone();
                self.add_file_to_study(&p);
                None
            }
            _ => Some(Deferred::StudyAddDialog),
        }
    }

    /// Study folder new build orders go into: the one selected in the Study
    /// panel (or the folder of the selected entry), else the top level.
    pub(crate) fn study_folder_target(&self) -> String {
        let folders = self.library.study_folders();
        match self.library.selected.and_then(|i| self.library.rows.get(i)).map(|r| r.target.clone()) {
            Some(Target::Folder(f)) => f,
            Some(Target::Entry(k, _)) => folders.get(k).cloned().unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// Adds the build order of a replay to the study: the replay opens, and
    /// the Save dialog comes up with the study folder chosen.
    pub(crate) fn study_add_replay(&mut self, path: &Path) {
        let folder = self.study_target.take();
        self.open(&path.to_string_lossy());
        if self.doc().is_some_and(|d| d.kind == Kind::Replay) {
            self.open_save_dialog(folder);
        }
    }

    pub(crate) fn study_save_as(&mut self, path: &Path) {
        match self.library.save_study_as(path) {
            Ok(()) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                if let Some(o) = &self.library.study {
                    self.settings.study = Some(o.path.clone());
                    self.settings.save();
                }
                self.set_notice(s::saved(&name));
            }
            Err(e) => self.set_notice(e.to_string()),
        }
        self.refresh_explorer();
        self.after_list_change();
    }

    pub(crate) fn study_export(&mut self, path: &Path) {
        match self.library.export_study(path) {
            Ok(n) => self.set_notice(s::study_exported(&path.file_name().unwrap_or_default().to_string_lossy(), n)),
            Err(e) => self.set_notice(e.to_string()),
        }
    }

    /// Where the Save dialogs of studies start, and the suggested name.
    pub(crate) fn study_suggestion(&self) -> (PathBuf, String) {
        match &self.library.study {
            Some(o) => (
                o.path.parent().map_or_else(settings::studies_dir, Path::to_path_buf),
                o.path.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
            ),
            None => (settings::studies_dir(), s::tr().study_untitled.to_owned()),
        }
    }

    /// After the study or the databases change: rows, details, layout.
    pub(crate) fn after_list_change(&mut self) {
        self.rebuild_list();
        self.update_details();
        self.relayout();
    }

    /// A click on a row of the Study or Database panel.
    pub(crate) fn list_click(&mut self, row: usize) {
        self.focus = Focus::Tree;
        self.search_focused = false;
        let Some(r) = self.library.rows.get(row) else { return };
        if r.kind == RowKind::Note {
            return;
        }
        self.library.selected = Some(row);
        if matches!(r.kind, RowKind::Folder { .. } | RowKind::Group { .. }) {
            self.library.toggle(row);
            self.rebuild_list();
        }
        self.update_details();
        self.relayout();
    }

    /// Double click or Enter on a row: opens its file.
    pub(crate) fn list_open(&mut self, row: usize) {
        if let Some(p) = self.library.row_path(row) {
            if p.exists() {
                self.open(&p.to_string_lossy());
            } else {
                self.set_notice(s::tr().study_missing_file.into());
            }
        }
    }

    /// Keys on the Study or Database list.
    pub(crate) fn list_key(&mut self, key: crate::ui::explorer::Key) {
        use crate::ui::explorer::Key;
        let n = self.library.rows.len();
        if n == 0 {
            return;
        }
        let cur = self.library.selected.unwrap_or(0);
        let page = ((self.shell.tree.bottom - self.shell.tree.top) / library::ROW_H) as usize;
        let next = match key {
            Key::Up => cur.saturating_sub(1),
            Key::Down => (cur + 1).min(n - 1),
            Key::Home => 0,
            Key::End => n - 1,
            Key::PageUp => cur.saturating_sub(page.max(1)),
            Key::PageDown => (cur + page.max(1)).min(n - 1),
            Key::Left | Key::Right => {
                let open = matches!(self.library.rows[cur].kind, RowKind::Folder { open: true } | RowKind::Group { open: true });
                if (key == Key::Left) == open {
                    self.library.toggle(cur);
                    self.rebuild_list();
                }
                cur
            }
            Key::Enter => {
                self.list_open(cur);
                return;
            }
        };
        self.library.selected = Some(next.min(self.library.rows.len().saturating_sub(1)));
        // Keep the selection in view.
        let view_h = self.shell.tree.bottom - self.shell.tree.top;
        let y = next as f32 * library::ROW_H;
        if y < self.library.scroll {
            self.library.scroll = y;
        } else if y + library::ROW_H > self.library.scroll + view_h {
            self.library.scroll = y + library::ROW_H - view_h;
        }
        self.update_details();
        self.relayout();
    }

    /// Delete on the Study list: takes the selected build order out of the study.
    pub(crate) fn list_delete(&mut self) {
        let Some(Target::Entry(f, e)) = self.library.selected.and_then(|i| self.library.rows.get(i)).map(|r| r.target.clone()) else {
            return;
        };
        let name = self.library.rows[self.library.selected.unwrap_or(0)].text.clone();
        match self.library.remove_entry(f, e) {
            Ok(()) => self.set_notice(s::removed_from_study(&name)),
            Err(err) => self.set_notice(err.to_string()),
        }
        self.after_list_change();
    }

    /// Details of the row selected in the Study or Database panel.
    pub(crate) fn list_details(&self) -> Option<Details> {
        let row = self.library.rows.get(self.library.selected?)?;
        match row.target {
            Target::DbEntry(d, e) => {
                let (name, lines) = self.library.db_details(d, e)?;
                Some(Details::Entry { name, lines })
            }
            Target::Entry(f, e) => {
                let path = self.library.entry_path(f, e)?;
                Self::file_details(&path, Kind::of_file(&path).unwrap_or(Kind::BuildOrder), row.text.clone())
            }
            _ => None,
        }
    }

    /// Path of the file the details stand for, in the panel shown.
    pub(crate) fn details_path(&self) -> Option<PathBuf> {
        match self.settings.panel {
            Panel::Explorer => self.explorer.selection().filter(|n| n.kind != Kind::Folder).map(|n| n.path.clone()),
            _ => self.library.selected.and_then(|r| self.library.row_path(r)),
        }
    }

    /// Typing in the search box of the Database, Maps and Players panels.
    pub(crate) fn search_char(&mut self, c: char) -> bool {
        let search = match self.settings.panel {
            _ if !self.search_focused => return false,
            Panel::Database => &mut self.library.search,
            Panel::Maps => &mut self.maps.search,
            Panel::Players => &mut self.players.search,
            Panel::Explorer | Panel::Study => return false,
        };
        match c {
            '\u{8}' => {
                search.pop();
            }
            '\u{1b}' => {
                search.clear();
                self.search_focused = false;
            }
            '\r' | '\n' | '\t' => self.search_focused = false,
            c if !c.is_control() => search.push(c),
            _ => return true,
        }
        if self.settings.panel == Panel::Maps {
            self.maps.search_changed();
            self.relayout();
            return true;
        }
        if self.settings.panel == Panel::Players {
            self.players.restart(&self.settings.players_seen);
            self.relayout();
            return true;
        }
        self.library.selected = None;
        self.library.scroll = 0.0;
        self.after_list_change();
        true
    }

    // --- Databases -------------------------------------------------------------

    /// The build order of the active document, if it is one.
    fn active_bo_file(&self) -> Option<buildorder::bo::BoFile> {
        self.doc().filter(|d| d.kind == Kind::BuildOrder).and_then(|d| d.file.clone())
    }

    /// Adds the active build order to the user's database.
    pub(crate) fn db_add_mine(&mut self) {
        let Some(f) = self.active_bo_file() else {
            self.set_notice(s::tr().db_need_bo.into());
            return;
        };
        match self.library.add_to_my_database(&f) {
            Ok(id) => {
                self.set_notice(s::db_added(&id));
                self.show_panel(Panel::Database);
            }
            Err(e) => self.set_notice(e.to_string()),
        }
        self.after_list_change();
    }

    /// Adds the build order selected in the Database panel to the open study.
    pub(crate) fn db_add_to_study(&mut self) {
        let path = match self.library.selected.and_then(|i| self.library.rows.get(i)).map(|r| r.target.clone()) {
            Some(Target::DbEntry(..)) => self.library.selected.and_then(|i| self.library.row_path(i)),
            _ => None,
        };
        match path {
            Some(p) => self.add_file_to_study(&p),
            None => self.set_notice(s::tr().db_select_first.into()),
        }
    }

    /// Opens the browser on the official database's suggestion form, filled
    /// in with the active build order. If it is too long for an address, it
    /// goes to the clipboard and the form opens empty of it.
    pub(crate) fn db_suggest(&mut self) {
        let Some(f) = self.active_bo_file() else {
            self.set_notice(s::tr().db_need_bo.into());
            return;
        };
        let text = f.to_text();
        let title = if f.title.is_empty() { s::tr().untitled.to_owned() } else { f.title.clone() };
        let mut url = format!(
            "https://github.com/{}/issues/new?template=suggest-build-order.yml&title={}&name={}&matchup={}",
            official::REPO,
            encode(&format!("[Build order] {title}")),
            encode(&title),
            encode(&f.matchup),
        );
        let aliases: Vec<String> = f.values("alias").collect();
        if !aliases.is_empty() {
            let _ = write!(url, "&aliases={}", encode(&aliases.join(", ")));
        }
        let with_bo = format!("{url}&bo={}", encode(&text));
        if with_bo.len() <= 7000 {
            launch::open_url(&with_bo);
            self.set_notice(s::tr().db_suggest_opened.into());
        } else {
            clipboard::set_text(&text);
            launch::open_url(&url);
            self.set_notice(s::tr().db_suggest_clipboard.into());
        }
    }

    /// Looks for the latest official release and installs it if it is newer,
    /// on a background thread; [`WM_DOWNLOADED`] reports the end.
    pub(crate) fn db_download(&mut self) {
        if self.downloading {
            return;
        }
        self.downloading = true;
        self.set_notice(s::tr().db_checking.into());
        let installed = self.library.official().map(|d| d.manifest.version.clone());
        let hwnd = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            let result = official::latest().and_then(|rel| {
                if installed.as_deref() == Some(rel.version.as_str()) {
                    Ok(Downloaded::UpToDate)
                } else {
                    official::download(&rel, &official::dir()).map(|()| Downloaded::Installed(rel.version))
                }
            });
            *DOWNLOAD.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(result);
            // SAFETY: posting a message has no memory requirements; a closed window just drops it.
            unsafe {
                let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_DOWNLOADED, WPARAM(0), LPARAM(0));
            }
        });
    }

    /// The download thread finished.
    pub(crate) fn download_done(&mut self) -> Option<Deferred> {
        self.downloading = false;
        let result = DOWNLOAD.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take()?;
        self.library.load_databases();
        self.after_list_change();
        let t = s::tr();
        match result {
            Ok(Downloaded::UpToDate) => {
                self.set_notice(s::db_up_to_date(&self.library.official().map(|d| d.manifest.version.clone()).unwrap_or_default()));
                None
            }
            Ok(Downloaded::Installed(v)) => {
                let n = self.library.official().map_or(0, |d| d.entries.len());
                self.set_notice(s::db_installed(&v, n));
                self.show_panel(Panel::Database);
                None
            }
            Err(e) => Some(Deferred::Message(t.db_download_title.into(), s::db_download_error(&e.to_string()))),
        }
    }
}

/// Percent-encoding for a URL query value.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => {
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn encodes_query_values() {
        assert_eq!(super::encode("9 Pool & 투"), "9%20Pool%20%26%20%ED%88%AC");
        assert_eq!(super::encode("a-b_c.d~"), "a-b_c.d~");
    }
}
