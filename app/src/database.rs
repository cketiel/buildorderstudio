//! Build order databases: a folder with a `database.txt` manifest and one
//! `.bo` file per build order under `builds/`. The official database and the
//! user's local ones share the format. See docs/STUDIES-AND-DATABASE.md.

// Not wired into the window yet.
#![allow(dead_code)]

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::bo::{BoFile, escape, unescape};

const MAGIC: &str = "BuildBase database";
const VERSION: u32 = 1;
pub const MANIFEST: &str = "database.txt";
pub const BUILDS: &str = "builds";

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    NotDatabase,
    NewerVersion(u32),
    Io(String),
}

/// The manifest, `database.txt`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Manifest {
    pub id: String,
    pub title: String,
    /// Release of the content, `2026.12.04`.
    pub version: String,
    /// Date of that release, `2026-12-04`.
    pub updated: String,
    /// Number of build orders, as published (the loaded count is what is shown).
    pub build_orders: usize,
    pub license: String,
    pub homepage: String,
    extra_keys: Vec<(String, String)>,
}

impl Manifest {
    pub fn to_text(&self) -> String {
        let mut out = format!("{MAGIC} {VERSION}\n");
        let mut key = |k: &str, v: &str| {
            if !v.is_empty() {
                out += &format!("{k} = {}\n", escape(v));
            }
        };
        key("id", &self.id);
        key("title", &self.title);
        key("version", &self.version);
        key("updated", &self.updated);
        key("build-orders", &self.build_orders.to_string());
        key("license", &self.license);
        key("homepage", &self.homepage);
        for (k, v) in &self.extra_keys {
            out += &format!("{k} = {v}\n");
        }
        out
    }

    pub fn parse(text: &str) -> Result<Manifest, Error> {
        let mut lines = text.trim_start_matches('\u{feff}').lines();
        let first = lines.next().unwrap_or("").trim();
        let version: u32 = first.strip_prefix(MAGIC).and_then(|v| v.trim().parse().ok()).ok_or(Error::NotDatabase)?;
        if version > VERSION {
            return Err(Error::NewerVersion(version));
        }
        let mut m = Manifest::default();
        for line in lines.map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "id" => m.id = unescape(v),
                "title" => m.title = unescape(v),
                "version" => m.version = unescape(v),
                "updated" => m.updated = unescape(v),
                "build-orders" => m.build_orders = v.parse().unwrap_or(0),
                "license" => m.license = unescape(v),
                "homepage" => m.homepage = unescape(v),
                _ => m.extra_keys.push((k.to_owned(), v.to_owned())),
            }
        }
        Ok(m)
    }
}

/// How strongly one build order beats another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strength {
    Hard,
    Soft,
}

/// A build order in a database.
#[derive(Clone, Debug)]
pub struct Entry {
    /// Stable id (`zvt-2-hatch-muta`): the `id` key, or the file name.
    pub id: String,
    pub path: PathBuf,
    pub bo: BoFile,
}

impl Entry {
    pub fn aliases(&self) -> Vec<String> {
        self.bo.values("alias").collect()
    }

    /// Build orders this one beats, as written in its file.
    pub fn counters(&self) -> Vec<(String, Strength)> {
        let hard = self.bo.values("counters").map(|v| (v, Strength::Hard));
        hard.chain(self.bo.values("counters-soft").map(|v| (v, Strength::Soft))).collect()
    }

    pub fn sources(&self) -> Vec<String> {
        self.bo.values("source").collect()
    }

    /// Whether a search text matches the title, an alias, the id or a tag.
    pub fn matches(&self, text: &str) -> bool {
        let text = text.to_lowercase();
        let hit = |s: &str| s.to_lowercase().contains(&text);
        hit(&self.bo.title) || hit(&self.id) || hit(&self.bo.tags) || self.aliases().iter().any(|a| hit(a))
    }
}

/// A problem found when checking a database (shown to maintainers in CI and
/// to users in their local databases).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// A file that is not a readable build order (path, reason).
    Unreadable(PathBuf, String),
    DuplicateId(String),
    /// A counter link to an id that does not exist (from, to).
    UnknownCounter(String, String),
}

#[derive(Clone, Debug, Default)]
pub struct Database {
    pub root: PathBuf,
    pub manifest: Manifest,
    pub entries: Vec<Entry>,
    pub problems: Vec<Problem>,
}

impl Database {
    /// Creates an empty local database in `root`.
    pub fn create(root: &Path, id: &str, title: &str) -> Result<Database, Error> {
        let manifest = Manifest { id: id.to_owned(), title: title.to_owned(), ..Manifest::default() };
        std::fs::create_dir_all(root.join(BUILDS)).map_err(io)?;
        std::fs::write(root.join(MANIFEST), manifest.to_text()).map_err(io)?;
        Ok(Database { root: root.to_owned(), manifest, ..Database::default() })
    }

    /// Reads a database folder: the manifest and every `.bo` under `builds/`.
    pub fn load(root: &Path) -> Result<Database, Error> {
        let text = std::fs::read_to_string(root.join(MANIFEST)).map_err(io)?;
        let manifest = Manifest::parse(&text)?;
        let mut db = Database { root: root.to_owned(), manifest, ..Database::default() };
        let mut files = Vec::new();
        collect(&root.join(BUILDS), &mut files);
        files.sort();
        let mut seen = HashSet::new();
        for path in files {
            let bo = match std::fs::read_to_string(&path) {
                Ok(t) => match BoFile::parse(&t) {
                    Ok(bo) => bo,
                    Err(e) => {
                        db.problems.push(Problem::Unreadable(path, format!("{e:?}")));
                        continue;
                    }
                },
                Err(e) => {
                    db.problems.push(Problem::Unreadable(path, e.to_string()));
                    continue;
                }
            };
            let id = bo.values("id").next().unwrap_or_else(|| path.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_owned());
            if !seen.insert(id.clone()) {
                db.problems.push(Problem::DuplicateId(id.clone()));
            }
            db.entries.push(Entry { id, path, bo });
        }
        for e in &db.entries {
            for (to, _) in e.counters() {
                if !seen.contains(&to) {
                    db.problems.push(Problem::UnknownCounter(e.id.clone(), to));
                }
            }
        }
        Ok(db)
    }

    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// Build orders that beat `id`: the reverse of the `counters` links.
    pub fn countered_by(&self, id: &str) -> Vec<(&Entry, Strength)> {
        self.entries.iter().flat_map(|e| e.counters().into_iter().filter(|(to, _)| to == id).map(move |(_, s)| (e, s))).collect()
    }

    /// Number of build orders per matchup (`PvZ` → 12), for the summary.
    pub fn by_matchup(&self) -> HashMap<String, usize> {
        let mut out = HashMap::new();
        for e in &self.entries {
            *out.entry(e.bo.matchup.clone()).or_insert(0) += 1;
        }
        out
    }

    /// Writes a build order into the database, under
    /// `builds/<race>/<matchup>/<id>.bo`, replacing one with the same id.
    pub fn save(&mut self, id: &str, bo: BoFile) -> Result<(), Error> {
        let race = bo.race.map_or("other", |r| match r {
            rep_core::header::Race::Protoss => "protoss",
            rep_core::header::Race::Terran => "terran",
            rep_core::header::Race::Zerg => "zerg",
            rep_core::header::Race::Other(_) => "other",
        });
        let matchup = if bo.matchup.is_empty() { "any".to_owned() } else { bo.matchup.to_lowercase() };
        let dir = self.root.join(BUILDS).join(race).join(matchup);
        std::fs::create_dir_all(&dir).map_err(io)?;
        let path = dir.join(format!("{id}.{}", crate::bo::EXTENSION));
        std::fs::write(&path, bo.to_text()).map_err(io)?;
        self.entries.retain(|e| e.id != id);
        self.entries.push(Entry { id: id.to_owned(), path, bo });
        self.manifest.build_orders = self.entries.len();
        std::fs::write(self.root.join(MANIFEST), self.manifest.to_text()).map_err(io)
    }
}

/// A stable id from a title and matchup: `ZvT` + `2 Hatch Muta` → `zvt-2-hatch-muta`.
pub fn make_id(matchup: &str, title: &str) -> String {
    let mut out = String::new();
    for c in format!("{matchup} {title}").chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_owned()
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(crate::bo::EXTENSION)) {
            out.push(path);
        }
    }
}

fn io(e: std::io::Error) -> Error {
    Error::Io(e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bo(text: &str) -> BoFile {
        BoFile::parse(text).unwrap()
    }

    #[test]
    fn manifest_round_trip() {
        let m = Manifest::parse(
            "BuildBase database 1\nid = buildbase-official\ntitle = BuildBase official database\nversion = 2026.12.04\nupdated = 2026-12-04\nbuild-orders = 2\nlicense = CC-BY-SA-4.0\n",
        )
        .unwrap();
        assert_eq!(m.build_orders, 2);
        assert_eq!(Manifest::parse(&m.to_text()).unwrap(), m);
        assert_eq!(Manifest::parse("BuildBase database 2\n"), Err(Error::NewerVersion(2)));
        assert_eq!(Manifest::parse("hello\n"), Err(Error::NotDatabase));
    }

    #[test]
    fn ids_are_stable_slugs() {
        assert_eq!(make_id("ZvT", "2 Hatch Muta"), "zvt-2-hatch-muta");
        assert_eq!(make_id("PvZ", "Forge FE (1 cannon)"), "pvz-forge-fe-1-cannon");
    }

    #[test]
    fn loads_checks_and_links_counters() {
        let root = std::env::temp_dir().join(format!("buildbase-db-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut db = Database::create(&root, "local", "My build orders").unwrap();
        db.save(
            "zvp-9-pool",
            bo("BuildBase build-order 1\ntitle = 9 Pool\nrace = Zerg\nmatchup = ZvP\nalias = 9풀\ncounters = pvz-14-nexus\ncounters-soft = pvz-ghost\n\n[steps]\n0:00 0 4/9 Drone\n"),
        )
        .unwrap();
        db.save("pvz-14-nexus", bo("BuildBase build-order 1\ntitle = 14 Nexus\nrace = Protoss\nmatchup = PvZ\n\n[steps]\n")).unwrap();
        let db = Database::load(&root).unwrap();
        assert_eq!(db.manifest.build_orders, 2);
        assert_eq!(db.entries.len(), 2);
        assert!(db.get("zvp-9-pool").unwrap().matches("9풀"));
        let by = db.countered_by("pvz-14-nexus");
        assert_eq!((by[0].0.id.as_str(), by[0].1), ("zvp-9-pool", Strength::Hard));
        assert_eq!(db.problems, [Problem::UnknownCounter("zvp-9-pool".into(), "pvz-ghost".into())]);
        assert_eq!(db.by_matchup()["ZvP"], 1);
        assert!(root.join("builds/zerg/zvp/zvp-9-pool.bo").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
