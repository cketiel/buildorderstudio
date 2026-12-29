//! The Study and Database panels of the side bar: the open study, the
//! databases (the official one and the user's own), and the rows the panels
//! show. Painting is in `shell`; reacting to input, in `app`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::{fmt, io};

use replay::header::Race;

use crate::settings::{self, Panel};
use crate::strings as s;
use buildorder::bo::BoFile;
use buildorder::study::{self, Kind as EntryKind, Study};
use buildorder_store::database::{self, Database};
use buildorder_store::study_folder;
use support::zip;

/// Why the library could not do what was asked. Its text is the message for
/// the user, in the interface language.
#[derive(Debug)]
pub(crate) enum Error {
    /// No study is open.
    NoStudy,
    /// A file that could not be opened.
    Read(io::Error),
    /// A file that could not be written, or another problem of the disk.
    Io(io::Error),
    /// A file that is not a study.
    Study(study::Error),
    /// A `.bosz` that is damaged or is not one.
    BadArchive,
    /// The user's own database could not be created or changed.
    Database(database::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoStudy => f.write_str(s::tr().study_none),
            Error::Read(e) => f.write_str(&s::read_error(e)),
            Error::Io(e) => e.fmt(f),
            Error::Study(e) => f.write_str(&s::study_error(e)),
            Error::BadArchive => f.write_str(s::tr().db_bad_archive),
            Error::Database(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

impl From<study::Error> for Error {
    fn from(e: study::Error) -> Self {
        Error::Study(e)
    }
}

impl From<database::Error> for Error {
    fn from(e: database::Error) -> Self {
        Error::Database(e)
    }
}

/// What a row shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RowKind {
    /// The study itself.
    StudyRoot,
    Folder {
        open: bool,
    },
    /// A build order or replay of the study: copied into it (`own`), found on disk.
    Entry {
        replay: bool,
        own: bool,
        found: bool,
    },
    /// A race or matchup group of the databases.
    Group {
        open: bool,
    },
    /// A build order of a database.
    DbEntry {
        official: bool,
    },
    /// A line of text that cannot be chosen.
    Note,
}

/// What a row stands for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Target {
    None,
    Folder(String),
    /// Folder index and entry index in the study.
    Entry(usize, usize),
    Group(String),
    /// Database index and entry index.
    DbEntry(usize, usize),
}

#[derive(Clone, Debug)]
pub(crate) struct Row {
    pub depth: u8,
    pub kind: RowKind,
    pub text: String,
    /// Smaller text after it (count, matchup, badge).
    pub sub: String,
    pub target: Target,
}

pub(crate) struct OpenStudy {
    pub path: PathBuf,
    pub study: Study,
}

#[derive(Default)]
pub(crate) struct Library {
    pub study: Option<OpenStudy>,
    /// Closed folders and groups (by path or group key).
    pub collapsed: HashSet<String>,
    /// Loaded databases: the official one first, if installed, then the user's.
    pub dbs: Vec<Database>,
    /// Text the database list is filtered with.
    pub search: String,
    pub rows: Vec<Row>,
    pub selected: Option<usize>,
    pub scroll: f32,
}

/// Height of a row, the same as the explorer's.
pub(crate) const ROW_H: f32 = crate::ui::explorer::ROW_H;

fn race_key(r: Option<Race>) -> &'static str {
    match r {
        Some(Race::Protoss) => "Protoss",
        Some(Race::Terran) => "Terran",
        Some(Race::Zerg) => "Zerg",
        _ => "—",
    }
}

/// Matchups a study for a race is organised in.
pub(crate) fn matchups_of(race: Race) -> [String; 3] {
    let l = race.letter();
    ["P", "T", "Z"].map(|o| format!("{l}v{o}"))
}

impl Library {
    pub(crate) fn new() -> Self {
        let mut lib = Library::default();
        lib.load_databases();
        lib
    }

    // --- Studies ------------------------------------------------------------

    /// Creates a study at `path` for a race (with a folder per matchup) and
    /// saves it.
    pub(crate) fn new_study(&mut self, path: &Path, race: Option<Race>) -> Result<(), Error> {
        let title = path.file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned());
        let mut st = Study::new(&title, race);
        if let Some(r) = race {
            for m in matchups_of(r) {
                st.folder_mut(&m);
            }
        }
        self.study = Some(OpenStudy { path: path.to_owned(), study: st });
        self.collapsed.clear();
        self.save_study()
    }

    /// Opens a `.bos` file, or imports a `.bosz` into the library and opens it.
    pub(crate) fn open_study(&mut self, path: &Path) -> Result<PathBuf, Error> {
        let is_zip = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("bosz"));
        let path = if is_zip { import(path, &settings::studies_dir())? } else { path.to_owned() };
        let text = std::fs::read_to_string(&path).map_err(Error::Read)?;
        let st = Study::parse(&text)?;
        self.study = Some(OpenStudy { path: path.clone(), study: st });
        self.collapsed.clear();
        Ok(path)
    }

    pub(crate) fn close_study(&mut self) {
        self.study = None;
    }

    /// Writes the open study; its folders are created on disk and its own
    /// files moved into them first.
    pub(crate) fn save_study(&mut self) -> Result<(), Error> {
        let Some(o) = &mut self.study else { return Ok(()) };
        if let Some(dir) = o.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        study_folder::organize(&mut o.study, &o.path)?;
        std::fs::write(&o.path, o.study.to_text())?;
        Ok(())
    }

    /// Folders of the open study (`""` is its top level), in the order shown.
    pub(crate) fn study_folders(&self) -> Vec<String> {
        self.study.as_ref().map_or(Vec::new(), |o| o.study.folders.iter().map(|f| f.path.clone()).collect())
    }

    /// The folder of the open study for a matchup ("`PvZ`"), if it has one.
    pub(crate) fn folder_for(&self, matchup: &str) -> Option<String> {
        let o = self.study.as_ref()?;
        o.study.folders.iter().find(|f| !matchup.is_empty() && f.path.eq_ignore_ascii_case(matchup)).map(|f| f.path.clone())
    }

    /// Writes a new build order into a folder of the open study and adds
    /// it. Returns the file's path.
    pub(crate) fn add_new_to_study(&mut self, folder: &str, title: &str, text: &str) -> Result<PathBuf, Error> {
        let o = self.study.as_mut().ok_or(Error::NoStudy)?;
        let stem = buildorder::bo::file_name(title);
        let stem = stem.trim_end_matches(".bo");
        let e = study_folder::add_new(&mut o.study, &o.path, folder, stem, buildorder::bo::EXTENSION, text.as_bytes())?;
        let path = Study::resolve(&o.path, &e);
        self.collapsed.remove(folder);
        self.save_study()?;
        Ok(path)
    }

    /// Adds a build order to the open study, copied into its folder, in the
    /// folder of its matchup if the study has one. Returns the folder.
    #[cfg(test)]
    pub(crate) fn add_to_study(&mut self, file: &Path) -> Result<String, Error> {
        self.add_to_study_in(file, None)
    }

    /// Adds a build order to the open study, copied into `folder` (`None`:
    /// the folder of its matchup, if the study has one). Returns the folder.
    pub(crate) fn add_to_study_in(&mut self, file: &Path, folder: Option<&str>) -> Result<String, Error> {
        let matchup = std::fs::read_to_string(file).ok().and_then(|t| BoFile::parse(&t).ok()).map(|b| b.matchup).unwrap_or_default();
        let folder = match folder {
            Some(f) => f.to_owned(),
            None => self.folder_for(&matchup).unwrap_or_default(),
        };
        let o = self.study.as_mut().ok_or(Error::NoStudy)?;
        study_folder::add_copy(&mut o.study, &o.path, &folder, file)?;
        self.collapsed.remove(&folder);
        self.save_study()?;
        Ok(folder)
    }

    /// Removes an entry from the study; a copy in the study's folder is
    /// deleted with it (a linked file is left alone).
    pub(crate) fn remove_entry(&mut self, folder: usize, index: usize) -> Result<(), Error> {
        let o = self.study.as_mut().ok_or(Error::NoStudy)?;
        let Some(f) = o.study.folders.get_mut(folder) else { return Ok(()) };
        if index >= f.entries.len() {
            return Ok(());
        }
        let e = f.entries.remove(index);
        if Study::is_own(&o.path, &e) {
            let _ = std::fs::remove_file(Study::resolve(&o.path, &e));
        }
        self.save_study()
    }

    /// Path of a study entry on disk.
    pub(crate) fn entry_path(&self, folder: usize, index: usize) -> Option<PathBuf> {
        let o = self.study.as_ref()?;
        let e = o.study.folders.get(folder)?.entries.get(index)?;
        Some(Study::resolve(&o.path, e))
    }

    /// Writes the study and every file it refers to as one `.bosz` file.
    pub(crate) fn export_study(&self, dest: &Path) -> Result<usize, Error> {
        let o = self.study.as_ref().ok_or(Error::NoStudy)?;
        let stem = dest.file_stem().map_or("study".into(), |s| s.to_string_lossy().into_owned());
        let mut st = o.study.clone();
        let mut files = Vec::new();
        let mut names = HashSet::new();
        for f in &mut st.folders {
            let sub = if f.path.is_empty() { String::new() } else { format!("{}/", f.path) };
            for e in &mut f.entries {
                let src = Study::resolve(&o.path, e);
                let Ok(data) = std::fs::read(&src) else { continue };
                let base = src.file_name().map_or("file".into(), |n| n.to_string_lossy().into_owned());
                let mut name = base.clone();
                let mut n = 2;
                while !names.insert(format!("{sub}{name}").to_lowercase()) {
                    name = format!("{n} {base}");
                    n += 1;
                }
                e.path = format!("{stem}/{sub}{name}");
                files.push(zip::File { path: e.path.clone(), data });
            }
        }
        let count = files.len();
        files.insert(0, zip::File { path: format!("{stem}.{}", study::EXTENSION), data: st.to_text().into_bytes() });
        std::fs::write(dest, zip::write(&files))?;
        Ok(count)
    }

    /// Saves a copy of the study (and its files) somewhere else and opens it.
    pub(crate) fn save_study_as(&mut self, dest: &Path) -> Result<(), Error> {
        if dest.extension().is_some_and(|e| e.eq_ignore_ascii_case("bosz")) {
            return self.export_study(dest).map(|_| ());
        }
        let tmp = std::env::temp_dir().join(format!("buildorderstudio-saveas-{}.bosz", std::process::id()));
        self.export_study(&tmp)?;
        let dir = dest.parent().unwrap_or(Path::new(""));
        let stem = dest.file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned());
        let bytes = std::fs::read(&tmp)?;
        let _ = std::fs::remove_file(&tmp);
        let files = zip::read(&bytes).map_err(|_| Error::BadArchive)?;
        let old_stem = tmp.file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned());
        for f in files {
            let rel = f.path.replacen(&old_stem, &stem, 1);
            let path = dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
            if let Some(p) = path.parent() {
                std::fs::create_dir_all(p)?;
            }
            std::fs::write(&path, f.data)?;
        }
        // The study text refers to the old folder name.
        let text = std::fs::read_to_string(dest)?;
        let text = text.replace(&format!("= {old_stem}/"), &format!("= {stem}/"));
        std::fs::write(dest, &text)?;
        self.open_study(dest).map(|_| ())
    }

    // --- Databases ----------------------------------------------------------

    /// Reads the official database (if installed) and the user's own.
    pub(crate) fn load_databases(&mut self) {
        self.dbs.clear();
        if let Ok(db) = Database::load(&crate::services::official::dir()) {
            self.dbs.push(db);
        }
        if let Ok(db) = Database::load(&settings::my_database_dir()) {
            self.dbs.push(db);
        }
    }

    pub(crate) fn official(&self) -> Option<&Database> {
        self.dbs.iter().find(|d| d.manifest.id == crate::services::official::ID)
    }

    fn is_official(&self, db: usize) -> bool {
        self.dbs.get(db).is_some_and(|d| d.manifest.id == crate::services::official::ID)
    }

    /// Adds a build order to the user's database (created if missing).
    /// Returns its id.
    pub(crate) fn add_to_my_database(&mut self, file: &BoFile) -> Result<String, Error> {
        let dir = settings::my_database_dir();
        let mut db = match Database::load(&dir) {
            Ok(db) => db,
            Err(_) => Database::create(&dir, "my-build-orders", s::tr().db_mine)?,
        };
        let mut bo = file.clone();
        let title = if bo.title.is_empty() { bo.player.clone() } else { bo.title.clone() };
        let base = bo.values("id").next().unwrap_or_else(|| database::make_id(&bo.matchup, &title));
        let base = if base.is_empty() { "build-order".to_owned() } else { base };
        let mut id = base.clone();
        let mut n = 2;
        while db.get(&id).is_some() {
            id = format!("{base}-{n}");
            n += 1;
        }
        bo.set_values("id", &[&id]);
        db.save(&id, bo)?;
        self.load_databases();
        Ok(id)
    }

    pub(crate) fn db_entry(&self, db: usize, entry: usize) -> Option<&database::Entry> {
        self.dbs.get(db)?.entries.get(entry)
    }

    // --- Rows ---------------------------------------------------------------

    /// Rebuilds the rows of a panel, keeping the selection on the same target.
    pub(crate) fn rebuild(&mut self, panel: Panel) {
        let keep = self.selected.and_then(|i| self.rows.get(i)).map(|r| r.target.clone());
        self.rows = match panel {
            Panel::Study => self.study_rows(),
            Panel::Database => self.database_rows(),
            Panel::Explorer | Panel::Maps | Panel::Players => Vec::new(),
        };
        self.selected = keep.and_then(|t| self.rows.iter().position(|r| r.target == t && t != Target::None));
    }

    fn study_rows(&self) -> Vec<Row> {
        let Some(o) = &self.study else { return Vec::new() };
        let st = &o.study;
        let mut rows = vec![Row {
            depth: 0,
            kind: RowKind::StudyRoot,
            text: if st.title.is_empty() { s::tr().study_untitled.into() } else { st.title.clone() },
            sub: st.race.map_or(String::new(), |r| race_key(Some(r)).to_owned()),
            target: Target::None,
        }];
        // Folders in tree order: each one after its parent.
        let mut hidden: Vec<String> = Vec::new();
        for (fi, f) in st.folders.iter().enumerate() {
            let depth = if f.path.is_empty() { 0 } else { f.path.matches('/').count() as u8 + 1 };
            if hidden.iter().any(|h| f.path.starts_with(&format!("{h}/")) || &f.path == h) {
                continue;
            }
            if !f.path.is_empty() {
                let open = !self.collapsed.contains(&f.path);
                let count = st
                    .folders
                    .iter()
                    .filter(|g| g.path == f.path || g.path.starts_with(&format!("{}/", f.path)))
                    .map(|g| g.entries.len())
                    .sum::<usize>();
                rows.push(Row {
                    depth,
                    kind: RowKind::Folder { open },
                    text: f.path.rsplit('/').next().unwrap_or(&f.path).to_owned(),
                    sub: count.to_string(),
                    target: Target::Folder(f.path.clone()),
                });
                if !open {
                    hidden.push(f.path.clone());
                    continue;
                }
            }
            for (ei, e) in f.entries.iter().enumerate() {
                let path = Study::resolve(&o.path, e);
                let name = path.file_stem().map_or(e.path.clone(), |n| n.to_string_lossy().into_owned());
                let found = path.exists();
                let own = Study::is_own(&o.path, e);
                rows.push(Row {
                    depth: depth + 1,
                    kind: RowKind::Entry { replay: e.kind == EntryKind::Replay, own, found },
                    text: name,
                    sub: if !found {
                        s::tr().study_missing.into()
                    } else if !own {
                        s::tr().study_linked.into()
                    } else {
                        String::new()
                    },
                    target: Target::Entry(fi, ei),
                });
            }
        }
        rows
    }

    fn database_rows(&self) -> Vec<Row> {
        /// A matching entry: its race and matchup groups, its database and its index there.
        struct Found<'a> {
            race: &'a str,
            matchup: String,
            db: usize,
            entry: usize,
        }

        let t = s::tr();
        let mut rows = Vec::new();
        let search = self.search.trim();
        // Every matching entry, grouped by race and matchup.
        let mut items: Vec<Found> = Vec::new();
        for (di, db) in self.dbs.iter().enumerate() {
            for (ei, e) in db.entries.iter().enumerate() {
                if search.is_empty() || e.matches(search) || e.bo.matchup.eq_ignore_ascii_case(search) {
                    let m = if e.bo.matchup.is_empty() { "—".to_owned() } else { e.bo.matchup.clone() };
                    items.push(Found { race: race_key(e.bo.race), matchup: m, db: di, entry: ei });
                }
            }
        }
        if self.dbs.is_empty() || self.dbs.iter().all(|d| d.entries.is_empty()) {
            rows.push(Row { depth: 0, kind: RowKind::Note, text: t.db_empty.into(), sub: String::new(), target: Target::None });
            return rows;
        }
        if items.is_empty() {
            rows.push(Row { depth: 0, kind: RowKind::Note, text: t.db_no_match.into(), sub: String::new(), target: Target::None });
            return rows;
        }
        items.sort_by(|a, b| {
            let ta = &self.dbs[a.db].entries[a.entry].bo.title;
            let tb = &self.dbs[b.db].entries[b.entry].bo.title;
            (a.race, &a.matchup, ta.to_lowercase()).cmp(&(b.race, &b.matchup, tb.to_lowercase()))
        });
        let mut i = 0;
        while i < items.len() {
            let race = items[i].race;
            let race_end = items[i..].iter().position(|x| x.race != race).map_or(items.len(), |p| i + p);
            let open = !self.collapsed.contains(race);
            rows.push(Row {
                depth: 0,
                kind: RowKind::Group { open },
                text: race.to_owned(),
                sub: (race_end - i).to_string(),
                target: Target::Group(race.to_owned()),
            });
            if open {
                let mut j = i;
                while j < race_end {
                    let m = items[j].matchup.clone();
                    let m_end = items[j..race_end].iter().position(|x| x.matchup != m).map_or(race_end, |p| j + p);
                    let key = format!("{race}/{m}");
                    let open = !self.collapsed.contains(&key);
                    rows.push(Row {
                        depth: 1,
                        kind: RowKind::Group { open },
                        text: m.clone(),
                        sub: (m_end - j).to_string(),
                        target: Target::Group(key),
                    });
                    if open {
                        for &Found { db: di, entry: ei, .. } in &items[j..m_end] {
                            let e = &self.dbs[di].entries[ei];
                            let official = self.is_official(di);
                            let title = if e.bo.title.is_empty() { e.id.clone() } else { e.bo.title.clone() };
                            let mut sub = e.aliases().join(", ");
                            if !official {
                                sub = if sub.is_empty() { t.db_not_official.into() } else { format!("{sub} · {}", t.db_not_official) };
                            }
                            rows.push(Row {
                                depth: 2,
                                kind: RowKind::DbEntry { official },
                                text: title,
                                sub,
                                target: Target::DbEntry(di, ei),
                            });
                        }
                    }
                    j = m_end;
                }
            }
            i = race_end;
        }
        rows
    }

    /// Opens or closes the folder or group of a row.
    pub(crate) fn toggle(&mut self, row: usize) {
        let key = match self.rows.get(row).map(|r| &r.target) {
            Some(Target::Folder(k) | Target::Group(k)) => k.clone(),
            _ => return,
        };
        if !self.collapsed.remove(&key) {
            self.collapsed.insert(key);
        }
    }

    /// The file a row stands for, if it is one.
    pub(crate) fn row_path(&self, row: usize) -> Option<PathBuf> {
        match self.rows.get(row)?.target {
            Target::Entry(f, e) => self.entry_path(f, e),
            Target::DbEntry(d, e) => Some(self.db_entry(d, e)?.path.clone()),
            _ => None,
        }
    }

    pub(crate) fn clamp_scroll(&mut self, view_h: f32) {
        let max = (self.rows.len() as f32 * ROW_H - view_h).max(0.0);
        self.scroll = self.scroll.clamp(0.0, max);
    }

    /// Lines describing a database entry, for the details under the list.
    pub(crate) fn db_details(&self, db: usize, entry: usize) -> Option<(String, Vec<String>)> {
        let e = self.db_entry(db, entry)?;
        let t = s::tr();
        let b = &e.bo;
        let first = |k: &str| b.values(k).next().unwrap_or_default();
        let mut lines = vec![
            [b.matchup.as_str(), &first("type"), &first("difficulty"), &first("era")]
                .iter()
                .filter(|x| !x.is_empty())
                .copied()
                .collect::<Vec<_>>()
                .join(" · "),
        ];
        let aliases = e.aliases();
        if !aliases.is_empty() {
            lines.push(aliases.join(", "));
        }
        let title_of =
            |id: &str| self.dbs.iter().flat_map(|d| d.entries.iter()).find(|x| x.id == id).map_or(id.to_owned(), |x| x.bo.title.clone());
        let beats: Vec<String> = e.counters().iter().map(|(id, _)| title_of(id)).collect();
        if !beats.is_empty() {
            lines.push(format!("{} {}", t.db_beats, beats.join(", ")));
        }
        let beaten: Vec<String> = self
            .dbs
            .iter()
            .flat_map(|d| d.countered_by(&e.id))
            .map(|(x, _)| if x.bo.title.is_empty() { x.id.clone() } else { x.bo.title.clone() })
            .collect();
        if !beaten.is_empty() {
            lines.push(format!("{} {}", t.db_beaten_by, beaten.join(", ")));
        }
        lines.push(s::bo_steps(b.steps.len()));
        let title = if b.title.is_empty() { e.id.clone() } else { b.title.clone() };
        Some((title, lines))
    }

    /// Summary of the official database for the panel header.
    pub(crate) fn official_summary(&self) -> String {
        match self.official() {
            Some(db) => s::db_official_summary(&db.manifest.version, db.entries.len()),
            None => s::tr().db_not_downloaded.into(),
        }
    }
}

/// Unpacks a `.bosz` into its own folder under `dir` (a free name is chosen)
/// and returns the path of its `.bos` file.
pub(crate) fn import(archive: &Path, dir: &Path) -> Result<PathBuf, Error> {
    let bytes = std::fs::read(archive).map_err(Error::Read)?;
    let files = zip::read(&bytes).map_err(|_| Error::BadArchive)?;
    let bos = files.iter().find(|f| !f.path.contains('/') && f.path.to_ascii_lowercase().ends_with(".bos")).ok_or(Error::BadArchive)?;
    let stem = bos.path.trim_end_matches(".bos").to_owned();
    let mut target = dir.join(&stem);
    let mut n = 2;
    while target.exists() {
        target = dir.join(format!("{stem} ({n})"));
        n += 1;
    }
    for f in &files {
        if !zip::safe_path(&f.path) {
            return Err(Error::BadArchive);
        }
        let path = target.join(f.path.replace('/', std::path::MAIN_SEPARATOR_STR));
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p)?;
        }
        std::fs::write(&path, &f.data)?;
    }
    Ok(target.join(&bos.path))
}

/// The build order file, if `path` is inside the official database (which
/// is replaced on every update, so it is never written to).
pub(crate) fn in_official(path: &Path) -> bool {
    let dir = crate::services::official::dir();
    path.starts_with(&dir) || settings::same_path(path.parent().unwrap_or(path), &dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("buildorderstudio-lib-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn study_for_a_race_files_build_orders_by_matchup_and_travels() {
        let dir = tmp("study");
        let bo_path = dir.join("Forge FE.bo");
        std::fs::write(&bo_path, "BuildOrderStudio build-order 1\ntitle = Forge FE\nrace = Protoss\nmatchup = PvZ\n\n[steps]\n").unwrap();
        let mut lib = Library::default();
        let path = dir.join("Studies").join("Protoss.bos");
        lib.new_study(&path, Some(Race::Protoss)).unwrap();
        assert_eq!(lib.add_to_study(&bo_path).unwrap(), "PvZ");
        lib.rebuild(Panel::Study);
        let texts: Vec<_> = lib.rows.iter().map(|r| r.text.as_str()).collect();
        assert_eq!(texts, ["Protoss", "PvP", "PvT", "PvZ", "Forge FE"]);
        assert_eq!(lib.row_path(4).unwrap(), dir.join("Studies").join("Protoss").join("PvZ").join("Forge FE.bo"));
        assert!(dir.join("Studies").join("Protoss").join("PvT").is_dir());
        lib.toggle(3);
        lib.rebuild(Panel::Study);
        assert_eq!(lib.rows.len(), 4);

        // Shared as one file, opened by someone else.
        let bosz = dir.join("Protoss.bosz");
        assert_eq!(lib.export_study(&bosz).unwrap(), 1);
        let mut other = Library::default();
        let opened = import(&bosz, &dir.join("Imported")).unwrap();
        other.open_study(&opened).unwrap();
        other.rebuild(Panel::Study);
        assert!(other.rows.iter().any(|r| r.text == "Forge FE" && matches!(r.kind, RowKind::Entry { found: true, own: true, .. })));
        let _ = std::fs::remove_dir_all(opened.parent().unwrap());

        // Removing an entry deletes its copy.
        lib.remove_entry(3, 0).unwrap();
        assert!(!dir.join("Studies").join("Protoss").join("PvZ").join("Forge FE.bo").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn imports_into_a_free_folder() {
        let dir = tmp("import");
        let files = vec![
            zip::File { path: "PvZ.bos".into(), data: b"BuildOrderStudio study 1\ntitle = PvZ\n\nbuild-order = PvZ/a.bo\n".to_vec() },
            zip::File { path: "PvZ/a.bo".into(), data: b"BuildOrderStudio build-order 1\n".to_vec() },
        ];
        let a = dir.join("a.bosz");
        std::fs::write(&a, zip::write(&files)).unwrap();
        let first = import(&a, &dir.join("Studies")).unwrap();
        let second = import(&a, &dir.join("Studies")).unwrap();
        assert_eq!(first, dir.join("Studies").join("PvZ").join("PvZ.bos"));
        assert_eq!(second, dir.join("Studies").join("PvZ (2)").join("PvZ.bos"));
        assert!(second.with_file_name("PvZ").join("a.bo").exists());
        let bad = vec![zip::File { path: "../evil.bos".into(), data: Vec::new() }];
        std::fs::write(&a, zip::write(&bad)).unwrap();
        assert!(import(&a, &dir.join("Studies")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
