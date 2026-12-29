//! Settings kept between sessions, and the folders the application uses.
//!
//! They live in `%APPDATA%\Build Order Studio\settings.ini`, a plain `key=value` text
//! file. A missing or damaged file just means the defaults; unknown keys are
//! ignored, so older and newer versions can share it.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_Documents, FOLDERID_RoamingAppData, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
use windows::core::GUID;

use crate::i18n::Lang;
use crate::strings as s;

/// Most files kept in the recent files list.
pub(crate) const MAX_RECENT: usize = 10;
/// Width of the side panel the first time.
pub(crate) const SIDEBAR_W: f32 = 280.0;

/// Panels of the side bar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Panel {
    /// Folders and files on disk.
    Explorer,
    /// The open study.
    Study,
    /// The build order databases: the official one and the user's own.
    Database,
    /// The known maps.
    Maps,
    /// The rankings of players and their games.
    Players,
}

impl Panel {
    fn key(self) -> &'static str {
        match self {
            Panel::Explorer => "explorer",
            Panel::Study => "study",
            Panel::Database => "database",
            Panel::Maps => "maps",
            Panel::Players => "players",
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Settings {
    /// Folder of the replays; `None` = StarCraft's own (see [`default_replays_dir`]).
    pub replays_dir: Option<PathBuf>,
    pub sidebar_visible: bool,
    pub sidebar_w: f32,
    /// The build order editor is shown next to a `.bo` document.
    pub editor_visible: bool,
    /// Width of the build order editor, in logical pixels.
    pub editor_w: f32,
    pub panel: Panel,
    /// Language chosen in the Language menu.
    pub lang: Option<Lang>,
    /// Recently opened files, most recent first.
    pub recent: Vec<PathBuf>,
    /// The study open in the Study panel, opened again at start.
    pub study: Option<PathBuf>,
    /// Players whose card was seen last, the latest first (see `ui::players::Who::key`).
    pub players_seen: Vec<String>,
    /// Maps opened last in the Maps space, the latest first, by their `MapId`.
    pub maps_seen: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            replays_dir: None,
            sidebar_visible: true,
            sidebar_w: SIDEBAR_W,
            editor_visible: true,
            editor_w: crate::ui::editor::PANEL_W,
            panel: Panel::Explorer,
            lang: None,
            recent: Vec::new(),
            study: None,
            players_seen: Vec::new(),
            maps_seen: Vec::new(),
        }
    }
}

/// A Windows known folder (Documents, `AppData`…), wherever the user has it:
/// moved to another drive or kept in `OneDrive`.
fn known_folder(id: &GUID) -> Option<PathBuf> {
    // SAFETY: the path Windows gives is read before it is freed, once, with `CoTaskMemFree`.
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let path = p.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(p.0 as *const _));
        path
    }
}

/// Where StarCraft saves replays: `Documents\StarCraft\Maps\Replays`, under
/// the Documents folder of whoever runs the application.
pub(crate) fn default_replays_dir() -> PathBuf {
    known_folder(&FOLDERID_Documents).unwrap_or_default().join("StarCraft").join("Maps").join("Replays")
}

/// The user's library: `Documents\Build Order Studio`, with the build orders and
/// studies Build Order Studio saves.
pub(crate) fn library_dir() -> PathBuf {
    known_folder(&FOLDERID_Documents).unwrap_or_default().join(s::APP_NAME)
}

/// Where studies are saved by default.
pub(crate) fn studies_dir() -> PathBuf {
    library_dir().join("Studies")
}

/// The user's own build order database.
pub(crate) fn my_database_dir() -> PathBuf {
    library_dir().join("Databases").join("My build orders")
}

/// Build Order Studio's own data, not meant to be edited: `%APPDATA%\Build Order Studio`.
pub(crate) fn data_dir() -> PathBuf {
    known_folder(&FOLDERID_RoamingAppData).unwrap_or_else(std::env::temp_dir).join(s::APP_NAME)
}

/// Where build orders are saved by default.
pub(crate) fn build_orders_dir() -> PathBuf {
    library_dir().join("Build orders")
}

/// Path of the settings file. `BUILDORDERSTUDIO_SETTINGS` points elsewhere, so
/// scripts (captures, benchmarks) leave the user's own settings alone.
fn file() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("BUILDORDERSTUDIO_SETTINGS") {
        return Some(PathBuf::from(p));
    }
    Some(known_folder(&FOLDERID_RoamingAppData)?.join(s::APP_NAME).join("settings.ini"))
}

impl Settings {
    /// The replays folder in use.
    pub(crate) fn replays_dir(&self) -> PathBuf {
        self.replays_dir.clone().unwrap_or_else(default_replays_dir)
    }

    /// Reads the settings, or returns the defaults.
    pub(crate) fn load() -> Self {
        file().and_then(|f| std::fs::read_to_string(f).ok()).map(|text| Self::parse(&text)).unwrap_or_default()
    }

    /// Reads the settings from the text of the file.
    fn parse(text: &str) -> Self {
        let mut st = Self::default();
        // A file saved by an editor may start with a byte order mark.
        for line in text.trim_start_matches('\u{feff}').lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            match key.trim() {
                "replays_dir" if !value.is_empty() => st.replays_dir = Some(PathBuf::from(value)),
                "sidebar_visible" => st.sidebar_visible = value != "0",
                "editor_visible" => st.editor_visible = value != "0",
                "editor_width" => st.editor_w = value.parse().unwrap_or(crate::ui::editor::PANEL_W),
                "sidebar_width" => st.sidebar_w = value.parse().unwrap_or(SIDEBAR_W),
                "panel" => {
                    st.panel = match value {
                        "study" => Panel::Study,
                        "database" => Panel::Database,
                        "maps" => Panel::Maps,
                        "players" => Panel::Players,
                        _ => Panel::Explorer,
                    }
                }
                "study" if !value.is_empty() => st.study = Some(PathBuf::from(value)),
                "language" => st.lang = Lang::from_code(value),
                "recent" if st.recent.len() < MAX_RECENT && !value.is_empty() => st.recent.push(PathBuf::from(value)),
                "player" if st.players_seen.len() < MAX_RECENT && !value.is_empty() => st.players_seen.push(value.to_owned()),
                "map" if st.maps_seen.len() < MAX_RECENT && !value.is_empty() => st.maps_seen.push(value.to_owned()),
                _ => {}
            }
        }
        st
    }

    /// Text of the settings file.
    fn to_text(&self) -> String {
        let mut out = String::from("; Build Order Studio settings\n");
        if let Some(d) = &self.replays_dir {
            let _ = writeln!(out, "replays_dir={}", d.display());
        }
        let _ = writeln!(out, "sidebar_visible={}", u8::from(self.sidebar_visible));
        let _ = writeln!(out, "sidebar_width={:.0}", self.sidebar_w);
        let _ = writeln!(out, "editor_visible={}", u8::from(self.editor_visible));
        let _ = writeln!(out, "editor_width={:.0}", self.editor_w);
        let _ = writeln!(out, "panel={}", self.panel.key());
        if let Some(st) = &self.study {
            let _ = writeln!(out, "study={}", st.display());
        }
        if let Some(l) = self.lang {
            let _ = writeln!(out, "language={}", l.code());
        }
        for r in &self.recent {
            let _ = writeln!(out, "recent={}", r.display());
        }
        for player in &self.players_seen {
            let _ = writeln!(out, "player={player}");
        }
        for map in &self.maps_seen {
            let _ = writeln!(out, "map={map}");
        }
        out
    }

    /// Writes the settings. Failing is not serious: the next session starts
    /// with the defaults.
    pub(crate) fn save(&self) {
        let Some(f) = file() else { return };
        if let Some(dir) = f.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(f, self.to_text());
    }

    /// Puts a file first in the recent files list.
    pub(crate) fn add_recent(&mut self, path: &Path) {
        self.recent.retain(|p| !same_path(p, path));
        self.recent.insert(0, path.to_path_buf());
        self.recent.truncate(MAX_RECENT);
    }
}

/// Tells whether two paths name the same file (Windows paths ignore case).
pub(crate) fn same_path(a: &Path, b: &Path) -> bool {
    a.as_os_str().to_string_lossy().eq_ignore_ascii_case(&b.as_os_str().to_string_lossy())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let mut st = Settings { sidebar_visible: false, sidebar_w: 333.0, panel: Panel::Study, lang: Some(Lang::Es), ..Default::default() };
        st.replays_dir = Some(PathBuf::from(r"D:\Replays"));
        st.add_recent(Path::new(r"C:\a.rep"));
        st.add_recent(Path::new(r"C:\b.rep"));
        st.add_recent(Path::new(r"c:\A.REP"));
        st.players_seen = vec!["korea:Snow".into(), "nick:a=b".into()];
        st.maps_seen = vec!["0123".into(), "4567".into()];
        let back = Settings::parse(&st.to_text());
        assert_eq!(back.maps_seen, st.maps_seen);
        assert_eq!(back.players_seen, st.players_seen);
        assert_eq!(back.replays_dir, st.replays_dir);
        assert!(!back.sidebar_visible);
        assert_eq!(back.sidebar_w, 333.0);
        assert_eq!(back.panel, Panel::Study);
        assert_eq!(back.lang, Some(Lang::Es));
        assert_eq!(back.recent, vec![PathBuf::from(r"c:\A.REP"), PathBuf::from(r"C:\b.rep")]);
    }

    #[test]
    fn damaged_file_gives_defaults() {
        let st = Settings::parse("nonsense\nsidebar_width=abc\n=\n");
        assert_eq!(st.sidebar_w, SIDEBAR_W);
        assert!(st.sidebar_visible);
        assert_eq!(Settings::parse("\u{feff}sidebar_width=300\n").sidebar_w, 300.0);
    }
}
