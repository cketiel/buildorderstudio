//! Build order databases: a folder with a `database.txt` manifest and one
//! `.bo` file per build order under `builds/`. The official database and the
//! user's local ones share the format. See docs/STUDIES-AND-DATABASE.md.

use std::collections::HashSet;
use std::fmt;
use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};

use buildorder::bo::{self, BoFile};
use buildorder::field::{escape, unescape};
use replay::header::Race;

use crate::files::files_with_extension;

const MAGIC: &str = "BuildOrderBase database";
const VERSION: u32 = 1;
/// Name of the manifest, at the root of a database.
pub const MANIFEST: &str = "database.txt";
/// Folder of the build orders.
pub const BUILDS: &str = "builds";

/// Why a database could not be read or written.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The manifest is not one of a database.
    NotDatabase,
    /// Written by a newer version of the format.
    NewerVersion(u32),
    /// A file could not be read or written.
    Io(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotDatabase => f.write_str("not a build order database"),
            Error::NewerVersion(version) => write!(f, "written by a newer version (format {version})"),
            Error::Io(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(error) => Some(error),
            Error::NotDatabase | Error::NewerVersion(_) => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Error::Io(error)
    }
}

/// The manifest, `database.txt`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Manifest {
    /// Its id, `buildorderstudio-official`.
    pub id: String,
    /// Its name.
    pub title: String,
    /// Release of the content, `2026.12.04`.
    pub version: String,
    /// Date of that release, `2026-12-04`.
    pub updated: String,
    /// Number of build orders, as published (the loaded count is what is shown).
    pub build_orders: usize,
    /// License of the content.
    pub license: String,
    /// Where to find it.
    pub homepage: String,
    extra_keys: Vec<(String, String)>,
}

impl Manifest {
    /// Text of the file.
    pub fn to_text(&self) -> String {
        let mut out = format!("{MAGIC} {VERSION}\n");
        let mut key = |k: &str, v: &str| {
            if !v.is_empty() {
                let _ = writeln!(out, "{k} = {}", escape(v));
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
            let _ = writeln!(out, "{k} = {v}");
        }
        out
    }

    /// Reads the manifest from its text.
    ///
    /// # Errors
    ///
    /// An [`Error`] if it is not a manifest, or a newer version wrote it.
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
    /// It wins most of the time.
    Hard,
    /// It has the advantage.
    Soft,
}

/// A build order in a database.
#[derive(Clone, Debug)]
pub struct Entry {
    /// Stable id (`zvt-2-hatch-muta`): the `id` key, or the file name.
    pub id: String,
    /// Where its file is.
    pub path: PathBuf,
    /// The build order.
    pub bo: BoFile,
}

impl Entry {
    /// Its other names.
    pub fn aliases(&self) -> Vec<String> {
        self.bo.values("alias").collect()
    }

    /// Build orders this one beats, as written in its file.
    pub fn counters(&self) -> Vec<(String, Strength)> {
        let hard = self.bo.values("counters").map(|v| (v, Strength::Hard));
        hard.chain(self.bo.values("counters-soft").map(|v| (v, Strength::Soft))).collect()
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
    /// An id two files share.
    DuplicateId(String),
    /// A counter link to an id that does not exist (from, to).
    UnknownCounter(String, String),
}

/// A database folder and what it holds.
#[derive(Clone, Debug, Default)]
pub struct Database {
    /// Its folder.
    pub root: PathBuf,
    /// Its manifest.
    pub manifest: Manifest,
    /// Its build orders, by path.
    pub entries: Vec<Entry>,
    /// What is wrong in it.
    pub problems: Vec<Problem>,
}

impl Database {
    /// Creates an empty local database in `root`.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] if the folder cannot be written.
    pub fn create(root: &Path, id: &str, title: &str) -> Result<Database, Error> {
        let manifest = Manifest { id: id.to_owned(), title: title.to_owned(), ..Manifest::default() };
        std::fs::create_dir_all(root.join(BUILDS))?;
        std::fs::write(root.join(MANIFEST), manifest.to_text())?;
        Ok(Database { root: root.to_owned(), manifest, ..Database::default() })
    }

    /// Reads a database folder: the manifest and every `.bo` under `builds/`.
    ///
    /// # Errors
    ///
    /// An [`Error`] if the manifest cannot be read. A build order that cannot
    /// is one of the [`Database::problems`].
    pub fn load(root: &Path) -> Result<Database, Error> {
        let text = std::fs::read_to_string(root.join(MANIFEST))?;
        let manifest = Manifest::parse(&text)?;
        let mut db = Database { root: root.to_owned(), manifest, ..Database::default() };
        let mut seen = HashSet::new();
        for path in files_with_extension(&root.join(BUILDS), bo::EXTENSION) {
            let bo = match std::fs::read_to_string(&path) {
                Ok(t) => match BoFile::parse(&t) {
                    Ok(bo) => bo,
                    Err(e) => {
                        db.problems.push(Problem::Unreadable(path, e.to_string()));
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

    /// The build order with this id.
    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// Build orders that beat `id`: the reverse of the `counters` links.
    pub fn countered_by(&self, id: &str) -> Vec<(&Entry, Strength)> {
        self.entries.iter().flat_map(|e| e.counters().into_iter().filter(|(to, _)| to == id).map(move |(_, s)| (e, s))).collect()
    }

    /// Writes a build order into the database, under
    /// `builds/<race>/<matchup>/<id>.bo`, replacing one with the same id.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] if it cannot be written.
    pub fn save(&mut self, id: &str, bo: BoFile) -> Result<(), Error> {
        let race = bo.race.map_or("other", |r| match r {
            Race::Protoss => "protoss",
            Race::Terran => "terran",
            Race::Zerg => "zerg",
            Race::Other(_) => "other",
        });
        let matchup = if bo.matchup.is_empty() { "any".to_owned() } else { bo.matchup.to_lowercase() };
        let dir = self.root.join(BUILDS).join(race).join(matchup);
        std::fs::create_dir_all(&dir)?;
        let path = dir.join(format!("{id}.{}", bo::EXTENSION));
        std::fs::write(&path, bo.to_text())?;
        self.entries.retain(|e| e.id != id);
        self.entries.push(Entry { id: id.to_owned(), path, bo });
        self.manifest.build_orders = self.entries.len();
        std::fs::write(self.root.join(MANIFEST), self.manifest.to_text())?;
        Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    fn bo(text: &str) -> BoFile {
        BoFile::parse(text).unwrap()
    }

    #[test]
    fn manifest_round_trip() {
        let m = Manifest::parse(
            "BuildOrderBase database 1\nid = buildorderstudio-official\ntitle = Build Order Base\nversion = 2026.12.04\nupdated = 2026-12-04\nbuild-orders = 2\nlicense = CC-BY-SA-4.0\n",
        )
        .unwrap();
        assert_eq!(m.build_orders, 2);
        assert_eq!(Manifest::parse(&m.to_text()).unwrap(), m);
        assert!(matches!(Manifest::parse("BuildOrderBase database 2\n"), Err(Error::NewerVersion(2))));
        assert!(matches!(Manifest::parse("hello\n"), Err(Error::NotDatabase)));
    }

    #[test]
    fn ids_are_stable_slugs() {
        assert_eq!(make_id("ZvT", "2 Hatch Muta"), "zvt-2-hatch-muta");
        assert_eq!(make_id("PvZ", "Forge FE (1 cannon)"), "pvz-forge-fe-1-cannon");
    }

    #[test]
    fn loads_checks_and_links_counters() {
        let root = std::env::temp_dir().join(format!("buildorderstudio-db-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut db = Database::create(&root, "local", "My build orders").unwrap();
        db.save(
            "zvp-9-pool",
            bo("BuildOrderStudio build-order 1\ntitle = 9 Pool\nrace = Zerg\nmatchup = ZvP\nalias = 9풀\ncounters = pvz-14-nexus\ncounters-soft = pvz-ghost\n\n[steps]\n0:00 0 4/9 Drone\n"),
        )
        .unwrap();
        db.save("pvz-14-nexus", bo("BuildOrderStudio build-order 1\ntitle = 14 Nexus\nrace = Protoss\nmatchup = PvZ\n\n[steps]\n"))
            .unwrap();
        let db = Database::load(&root).unwrap();
        assert_eq!(db.manifest.build_orders, 2);
        assert_eq!(db.entries.len(), 2);
        assert!(db.get("zvp-9-pool").unwrap().matches("9풀"));
        let by = db.countered_by("pvz-14-nexus");
        assert_eq!((by[0].0.id.as_str(), by[0].1), ("zvp-9-pool", Strength::Hard));
        assert_eq!(db.problems, [Problem::UnknownCounter("zvp-9-pool".into(), "pvz-ghost".into())]);
        assert!(root.join("builds/zerg/zvp/zvp-9-pool.bo").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
