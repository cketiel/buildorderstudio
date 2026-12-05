//! Studies (`.bos`): a repertoire of build orders in virtual folders.
//!
//! A study keeps its build orders in a folder of the same name next to it
//! (`PvZ repertoire.bos` and `PvZ repertoire\`) and refers to them by paths
//! relative to the `.bos` file. Each folder of the study is a real folder
//! inside that one (`PvZ repertoire\Openings\`). See docs/FILE-FORMATS.md and
//! docs/STUDIES-AND-DATABASE.md.

use std::path::{Path, PathBuf};

use crate::bo::{escape, race_from_name, race_name, unescape};
use rep_core::header::Race;

const MAGIC: &str = "BuildOrderStudio study";
const VERSION: u32 = 1;
/// File extension.
pub const EXTENSION: &str = "bos";

/// Why a `.bos` file could not be read.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    NotStudy,
    NewerVersion(u32),
    /// A line that cannot be understood (line number, from 1).
    BadLine(usize),
}

/// What an entry refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    BuildOrder,
    Replay,
}

impl Kind {
    fn key(self) -> &'static str {
        match self {
            Kind::BuildOrder => "build-order",
            Kind::Replay => "replay",
        }
    }
}

/// A file in the study, as written: a path relative to the `.bos` file,
/// with `/` as separator.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub kind: Kind,
    pub path: String,
}

/// A virtual folder (`a/b`; empty for the study's root) and its entries,
/// in the order shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Folder {
    pub path: String,
    pub entries: Vec<Entry>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Study {
    pub title: String,
    /// The race the repertoire is for, if it is for one.
    pub race: Option<Race>,
    pub notes: String,
    /// The root first, then the folders in the order shown.
    pub folders: Vec<Folder>,
    extra_keys: Vec<(String, String)>,
}

impl Study {
    pub fn new(title: &str, race: Option<Race>) -> Study {
        Study { title: title.to_owned(), race, folders: vec![Folder::default()], ..Study::default() }
    }

    /// The folder with this path, created (empty, at the end) if missing;
    /// its parents are created as well, so the tree has no gaps.
    pub fn folder_mut(&mut self, path: &str) -> &mut Folder {
        let path = path.trim_matches('/');
        if let Some((parent, _)) = path.rsplit_once('/') {
            self.folder_mut(parent);
        }
        if self.folders.is_empty() {
            self.folders.push(Folder::default());
        }
        let i = match self.folders.iter().position(|f| f.path == path) {
            Some(i) => i,
            None => {
                self.folders.push(Folder { path: path.to_owned(), entries: Vec::new() });
                self.folders.len() - 1
            }
        };
        &mut self.folders[i]
    }

    /// Removes a folder, its subfolders and their entries.
    #[allow(dead_code)] // folder editing and links, not offered in the panel yet
    pub fn remove_folder(&mut self, path: &str) {
        let prefix = format!("{path}/");
        self.folders.retain(|f| f.path.is_empty() || (f.path != path && !f.path.starts_with(&prefix)));
    }

    /// Renames a folder and its subfolders.
    #[allow(dead_code)] // folder editing and links, not offered in the panel yet
    pub fn rename_folder(&mut self, from: &str, to: &str) {
        let prefix = format!("{from}/");
        for f in &mut self.folders {
            if f.path == from {
                f.path = to.to_owned();
            } else if let Some(rest) = f.path.strip_prefix(&prefix) {
                f.path = format!("{to}/{rest}");
            }
        }
    }

    pub fn entries(&self) -> impl Iterator<Item = (&Folder, &Entry)> {
        self.folders.iter().flat_map(|f| f.entries.iter().map(move |e| (f, e)))
    }

    /// Absolute path of an entry, given where the study is.
    pub fn resolve(study_file: &Path, entry: &Entry) -> PathBuf {
        let base = study_file.parent().unwrap_or(Path::new(""));
        base.join(entry.path.replace('/', std::path::MAIN_SEPARATOR_STR))
    }

    /// Folder next to the study that holds its build orders.
    pub fn content_dir(study_file: &Path) -> PathBuf {
        study_file.with_extension("")
    }

    /// Folder on disk of a study folder: `<study>/<folder path>`.
    pub fn folder_dir(study_file: &Path, folder: &str) -> PathBuf {
        let mut dir = Self::content_dir(study_file);
        for part in folder.split('/').filter(|p| !p.is_empty()) {
            dir.push(part);
        }
        dir
    }

    /// Entry path of a file in a study folder.
    fn entry_path(study_file: &Path, folder: &str, name: &str) -> String {
        let dir = Self::content_dir(study_file);
        let dir_name = dir.file_name().and_then(|s| s.to_str()).unwrap_or_default();
        let folder = folder.trim_matches('/');
        if folder.is_empty() { format!("{dir_name}/{name}") } else { format!("{dir_name}/{folder}/{name}") }
    }

    /// A file name not taken in `dir`: `stem.ext`, `stem (2).ext`…
    fn free_name(dir: &Path, stem: &str, ext: &str) -> String {
        let mut name = format!("{stem}.{ext}");
        let mut n = 2;
        while dir.join(&name).exists() {
            name = format!("{stem} ({n}).{ext}");
            n += 1;
        }
        name
    }

    /// Adds a build order to a folder by copying it into that folder of the
    /// study on disk (a free name is chosen if one is taken). Returns the entry.
    pub fn add_copy(&mut self, study_file: &Path, folder: &str, source: &Path) -> std::io::Result<Entry> {
        let data = std::fs::read(source)?;
        let stem = source.file_stem().and_then(|s| s.to_str()).unwrap_or("build order");
        let ext = source.extension().and_then(|s| s.to_str()).unwrap_or(crate::bo::EXTENSION);
        self.add_new(study_file, folder, stem, ext, &data)
    }

    /// Adds a new file to a folder, written with `data`. Returns the entry.
    pub fn add_new(&mut self, study_file: &Path, folder: &str, stem: &str, ext: &str, data: &[u8]) -> std::io::Result<Entry> {
        let dir = Self::folder_dir(study_file, folder);
        std::fs::create_dir_all(&dir)?;
        let name = Self::free_name(&dir, stem, ext);
        std::fs::write(dir.join(&name), data)?;
        let kind = if ext.eq_ignore_ascii_case("rep") { Kind::Replay } else { Kind::BuildOrder };
        let entry = Entry { kind, path: Self::entry_path(study_file, folder, &name) };
        self.folder_mut(folder).entries.push(entry.clone());
        Ok(entry)
    }

    /// Makes the folders real: each folder of the study exists on disk, and
    /// each file copied into the study sits in its folder's directory (files
    /// of studies made before, all in the top directory, are moved there).
    pub fn organize(&mut self, study_file: &Path) -> std::io::Result<()> {
        for k in 0..self.folders.len() {
            let path = self.folders[k].path.clone();
            std::fs::create_dir_all(Self::folder_dir(study_file, &path))?;
            for e in &mut self.folders[k].entries {
                if !Self::is_own(study_file, e) {
                    continue;
                }
                let name = e.path.rsplit('/').next().unwrap_or_default().to_owned();
                let want = Self::entry_path(study_file, &path, &name);
                if e.path == want {
                    continue;
                }
                let from = Self::resolve(study_file, e);
                if !from.exists() {
                    continue;
                }
                let dir = Self::folder_dir(study_file, &path);
                let stem = from.file_stem().and_then(|s| s.to_str()).unwrap_or("build order").to_owned();
                let ext = from.extension().and_then(|s| s.to_str()).unwrap_or(crate::bo::EXTENSION).to_owned();
                let free = Self::free_name(&dir, &stem, &ext);
                std::fs::rename(&from, dir.join(&free))?;
                e.path = Self::entry_path(study_file, &path, &free);
            }
        }
        Ok(())
    }

    /// Adds a reference to a file kept elsewhere (shown with a link icon).
    #[allow(dead_code)] // folder editing and links, not offered in the panel yet
    pub fn add_link(&mut self, study_file: &Path, folder: &str, kind: Kind, target: &Path) -> Entry {
        let base = study_file.parent().unwrap_or(Path::new(""));
        let entry = Entry { kind, path: relative(base, target) };
        self.folder_mut(folder).entries.push(entry.clone());
        entry
    }

    /// Whether an entry lives in the study's own folder (copied) rather
    /// than somewhere else (linked).
    pub fn is_own(study_file: &Path, entry: &Entry) -> bool {
        let dir = Self::content_dir(study_file);
        let name = dir.file_name().and_then(|s| s.to_str()).unwrap_or_default();
        entry.path.starts_with(&format!("{name}/"))
    }

    pub fn to_text(&self) -> String {
        let mut out = format!("{MAGIC} {VERSION}\n");
        let mut key = |k: &str, v: &str| {
            if !v.is_empty() {
                out += &format!("{k} = {}\n", escape(v));
            }
        };
        key("title", &self.title);
        key("race", self.race.map_or("", race_name));
        key("notes", &self.notes);
        for (k, v) in &self.extra_keys {
            out += &format!("{k} = {v}\n");
        }
        for f in &self.folders {
            if !f.path.is_empty() {
                out += &format!("\n[folder \"{}\"]\n", f.path.replace('"', "'"));
            } else if !f.entries.is_empty() {
                out.push('\n');
            }
            for e in &f.entries {
                out += &format!("{} = {}\n", e.kind.key(), e.path);
            }
        }
        out
    }

    pub fn parse(text: &str) -> Result<Study, Error> {
        let mut lines = text.trim_start_matches('\u{feff}').lines().enumerate();
        let first = lines.next().map_or("", |(_, l)| l.trim());
        let version: u32 = first.strip_prefix(MAGIC).and_then(|v| v.trim().parse().ok()).ok_or(Error::NotStudy)?;
        if version > VERSION {
            return Err(Error::NewerVersion(version));
        }
        let mut s = Study { folders: vec![Folder::default()], ..Study::default() };
        let mut current = 0;
        for (i, raw) in lines {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(inner) = line.strip_prefix("[folder").and_then(|r| r.strip_suffix(']')) {
                let path = inner.trim().trim_matches('"').trim_matches('/');
                s.folder_mut(path);
                current = s.folders.iter().position(|f| f.path == path).unwrap_or(0);
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { return Err(Error::BadLine(i + 1)) };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "build-order" => s.folders[current].entries.push(Entry { kind: Kind::BuildOrder, path: v.to_owned() }),
                "replay" => s.folders[current].entries.push(Entry { kind: Kind::Replay, path: v.to_owned() }),
                // Header keys belong before the first folder.
                "title" if current == 0 => s.title = unescape(v),
                "race" if current == 0 => s.race = race_from_name(v),
                "notes" if current == 0 => s.notes = unescape(v),
                _ => s.extra_keys.push((k.to_owned(), v.to_owned())),
            }
        }
        Ok(s)
    }
}

/// `target` relative to `base`, with `/` as separator (`..` where needed).
#[allow(dead_code)] // folder editing and links, not offered in the panel yet
fn relative(base: &Path, target: &Path) -> String {
    let b: Vec<_> = base.components().collect();
    let t: Vec<_> = target.components().collect();
    let same = b.iter().zip(&t).take_while(|(x, y)| x == y).count();
    if same == 0 && !b.is_empty() {
        // Another drive: keep it absolute.
        return target.to_string_lossy().replace('\\', "/");
    }
    let mut parts: Vec<String> = vec!["..".to_owned(); b.len() - same];
    parts.extend(t[same..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned()));
    parts.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "BuildOrderStudio study 1
title = PvZ repertoire
race = Protoss
notes = What to play against each Zerg opening.

[folder \"Openings\"]
build-order = PvZ repertoire/2 Gate Zealot.bo
build-order = PvZ repertoire/Forge FE.bo

[folder \"Openings/Against 9 pool\"]
build-order = PvZ repertoire/1 Gate Core vs 9 pool.bo

[folder \"Games\"]
replay = ../Replays/Krasnov - Apolo - 1.rep
";

    #[test]
    fn round_trip() {
        let s = Study::parse(SAMPLE).unwrap();
        assert_eq!(s.title, "PvZ repertoire");
        assert_eq!(s.race, Some(Race::Protoss));
        assert_eq!(s.folders.len(), 4);
        assert_eq!(s.folders[2].path, "Openings/Against 9 pool");
        assert_eq!(s.folders[3].entries[0].kind, Kind::Replay);
        assert_eq!(Study::parse(&s.to_text()).unwrap(), s);
        assert_eq!(s.to_text(), SAMPLE);
    }

    #[test]
    fn rejects_other_files_and_newer_versions() {
        assert_eq!(Study::parse("BuildOrderStudio build-order 1\n"), Err(Error::NotStudy));
        assert_eq!(Study::parse("BuildOrderStudio study 9\n"), Err(Error::NewerVersion(9)));
    }

    #[test]
    fn folders_keep_their_parents_and_move_together() {
        let mut s = Study::new("x", None);
        s.folder_mut("vs Zerg/9 pool");
        assert_eq!(s.folders.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["", "vs Zerg", "vs Zerg/9 pool"]);
        s.rename_folder("vs Zerg", "PvZ");
        assert_eq!(s.folders[2].path, "PvZ/9 pool");
        s.remove_folder("PvZ");
        assert_eq!(s.folders.len(), 1);
    }

    #[test]
    fn copies_and_links() {
        let dir = std::env::temp_dir().join(format!("buildorderstudio-study-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Build orders")).unwrap();
        let src = dir.join("Build orders").join("Forge FE.bo");
        std::fs::write(&src, "BuildOrderStudio build-order 1\n").unwrap();
        let file = dir.join("Studies").join("PvZ.bos");
        let mut s = Study::new("PvZ", Some(Race::Protoss));
        let a = s.add_copy(&file, "Openings", &src).unwrap();
        let b = s.add_copy(&file, "Openings", &src).unwrap();
        assert_eq!(a.path, "PvZ/Openings/Forge FE.bo");
        assert_eq!(b.path, "PvZ/Openings/Forge FE (2).bo");
        assert!(Study::resolve(&file, &b).exists());
        assert!(Study::is_own(&file, &a));
        let l = s.add_link(&file, "", Kind::BuildOrder, &src);
        assert_eq!(l.path, "../Build orders/Forge FE.bo");
        assert!(!Study::is_own(&file, &l));
        assert!(Study::resolve(&file, &l).exists());
        // A study from before real folders: its copies move into their folder.
        let old = s.folder_mut("Games");
        std::fs::write(
            dir.join("Studies").join("PvZ").join("game.bo"),
            "BuildOrderStudio build-order 1
",
        )
        .unwrap();
        old.entries.push(Entry { kind: Kind::BuildOrder, path: "PvZ/game.bo".into() });
        s.organize(&file).unwrap();
        let moved = &s.folders.iter().find(|f| f.path == "Games").unwrap().entries[0];
        assert_eq!(moved.path, "PvZ/Games/game.bo");
        assert!(Study::resolve(&file, moved).exists());
        assert!(Study::folder_dir(&file, "Openings").is_dir());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
