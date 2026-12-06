//! Proposal files (`.bop`): changes to the official database packed in a zip,
//! for contributors without GitHub.
//!
//! The archive holds `proposal.txt` (who, why, against which release), an
//! optional `deleted.txt` (one repository path per line) and every changed file
//! at its repository path: `builds/<race>/<matchup>/<id>.bo` or
//! `help/<lang>/builds/<id>.md`. Nothing else is accepted.

use std::path::Path;

use crate::{bo, zip};

const MAGIC: &str = "BuildOrderStudio proposal";
const VERSION: u32 = 1;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Proposal {
    /// The name to credit.
    pub contributor: String,
    /// How to reach them (optional).
    pub contact: String,
    /// What changed and why.
    pub comment: String,
    /// The database release the changes were made against.
    pub base_version: String,
    pub app_version: String,
    /// `YYYY-MM-DD`.
    pub date: String,
    pub files: Vec<zip::File>,
    pub deleted: Vec<String>,
}

/// A path the proposal may touch.
pub fn allowed_path(path: &str) -> bool {
    if !zip::safe_path(path) {
        return false;
    }
    let parts: Vec<&str> = path.split('/').collect();
    match parts.as_slice() {
        ["builds", race, matchup, file] => {
            ["protoss", "terran", "zerg"].contains(race) && matchup.len() == 3 && file.ends_with(".bo") && file.len() > 3
        }
        ["help", lang, "builds", file] => !lang.is_empty() && file.ends_with(".md") && file.len() > 3,
        _ => false,
    }
}

/// Today as `YYYY-MM-DD` (UTC).
pub fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    civil_date(secs / 86_400)
}

/// Days since 1970-01-01 as `YYYY-MM-DD` (Howard Hinnant's algorithm).
fn civil_date(days: u64) -> String {
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

fn one_line(s: &str) -> String {
    s.replace(['\r', '\n'], " ").trim().to_owned()
}

impl Proposal {
    /// Packs the proposal. Every build order that does not credit the
    /// contributor yet gets a `contributor` line.
    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        let mut out = vec![];
        let mut text = format!("{MAGIC} {VERSION}\n");
        for (k, v) in [
            ("contributor", &self.contributor),
            ("contact", &self.contact),
            ("comment", &self.comment),
            ("base-version", &self.base_version),
            ("app-version", &self.app_version),
            ("date", &self.date),
        ] {
            if !v.is_empty() {
                text += &format!("{k} = {}\n", one_line(v));
            }
        }
        out.push(zip::File { path: "proposal.txt".into(), data: text.into_bytes() });
        if !self.deleted.is_empty() {
            out.push(zip::File { path: "deleted.txt".into(), data: (self.deleted.join("\n") + "\n").into_bytes() });
        }
        for f in &self.files {
            if !allowed_path(&f.path) {
                return Err(format!("{}: not a database path", f.path));
            }
            let mut data = f.data.clone();
            if f.path.ends_with(".bo") {
                let text = String::from_utf8(data).map_err(|_| format!("{}: not UTF-8", f.path))?;
                let mut file = bo::BoFile::parse(&text).map_err(|e| format!("{}: {e:?}", f.path))?;
                if !self.contributor.is_empty() && !file.contributors().iter().any(|c| c.name == self.contributor) {
                    let what = if self.comment.is_empty() { "proposal".to_owned() } else { one_line(&self.comment) };
                    file.add_contributor(&bo::Contributor {
                        name: one_line(&self.contributor),
                        what,
                        date: self.date.clone(),
                        link: String::new(),
                    });
                }
                data = file.to_text().into_bytes();
            }
            out.push(zip::File { path: f.path.clone(), data });
        }
        Ok(zip::write(&out))
    }

    /// Reads and checks a proposal file.
    pub fn from_bytes(bytes: &[u8]) -> Result<Proposal, String> {
        let entries = zip::read(bytes).ok_or("not a zip archive")?;
        let mut p = Proposal::default();
        let mut seen_header = false;
        for e in entries {
            match e.path.as_str() {
                "proposal.txt" => {
                    let text = String::from_utf8_lossy(&e.data);
                    let mut lines = text.trim_start_matches('\u{feff}').lines();
                    let version: u32 = lines
                        .next()
                        .unwrap_or("")
                        .trim()
                        .strip_prefix(MAGIC)
                        .and_then(|v| v.trim().parse().ok())
                        .ok_or("not a proposal")?;
                    if version > VERSION {
                        return Err(format!("made by a newer version (format {version})"));
                    }
                    for line in lines {
                        let Some((k, v)) = line.split_once('=') else { continue };
                        let v = v.trim().to_owned();
                        match k.trim() {
                            "contributor" => p.contributor = v,
                            "contact" => p.contact = v,
                            "comment" => p.comment = v,
                            "base-version" => p.base_version = v,
                            "app-version" => p.app_version = v,
                            "date" => p.date = v,
                            _ => {}
                        }
                    }
                    seen_header = true;
                }
                "deleted.txt" => {
                    for line in String::from_utf8_lossy(&e.data).lines().map(str::trim).filter(|l| !l.is_empty()) {
                        if !allowed_path(line) {
                            return Err(format!("{line}: not a database path"));
                        }
                        p.deleted.push(line.to_owned());
                    }
                }
                path if path.ends_with('/') => {}
                path => {
                    if !allowed_path(path) {
                        return Err(format!("{path}: not a database path"));
                    }
                    let text = std::str::from_utf8(&e.data).map_err(|_| format!("{path}: not UTF-8"))?;
                    if path.ends_with(".bo") {
                        bo::BoFile::parse(text).map_err(|err| format!("{path}: {err:?}"))?;
                    }
                    p.files.push(e);
                }
            }
        }
        if !seen_header {
            return Err("proposal.txt is missing".into());
        }
        if p.contributor.is_empty() {
            return Err("proposal.txt names no contributor".into());
        }
        Ok(p)
    }

    /// What applying it to a database checkout would do, one line per file.
    pub fn changes(&self, root: &Path) -> Vec<String> {
        let mut out = vec![];
        for f in &self.files {
            let old = std::fs::read(root.join(&f.path)).ok();
            out.push(match old {
                None => format!("new      {}", f.path),
                Some(o) if o == f.data => format!("same     {}", f.path),
                Some(_) => format!("changed  {}", f.path),
            });
        }
        out.extend(self.deleted.iter().map(|d| format!("deleted  {d}")));
        out
    }

    /// Writes the files into a database checkout.
    pub fn apply(&self, root: &Path) -> std::io::Result<()> {
        for f in &self.files {
            let path = root.join(&f.path);
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(path, &f.data)?;
        }
        for d in &self.deleted {
            let path = root.join(d);
            if path.exists() {
                std::fs::remove_file(path)?;
            }
        }
        Ok(())
    }
}

/// The database checkout a file belongs to: the nearest folder above it with
/// a `database.txt` and a `builds` folder.
pub fn database_root(path: &Path) -> Option<std::path::PathBuf> {
    path.ancestors().skip(1).find(|d| d.join("database.txt").is_file() && d.join("builds").is_dir()).map(Path::to_path_buf)
}

/// Name to credit when the app exports a proposal: the Windows user name
/// until the editor has a field for it.
pub fn default_contributor() -> String {
    std::env::var("USERNAME").unwrap_or_default()
}

/// Packs one build order of a database checkout, with its help pages in every
/// language, into a proposal file. Returns the number of files packed.
pub fn export_build_order(bo_path: &Path, out: &Path, name: &str) -> Result<usize, String> {
    let p = build_order_proposal(bo_path, name)?;
    let n = p.files.len();
    std::fs::write(out, p.to_bytes()?).map_err(|e| e.to_string())?;
    Ok(n)
}

/// One build order of a database checkout with its help pages in every
/// language, as a proposal.
pub fn build_order_proposal(bo_path: &Path, name: &str) -> Result<Proposal, String> {
    let root = database_root(bo_path).ok_or("the build order is not inside a copy of the database")?;
    let rel = bo_path.strip_prefix(&root).map_err(|e| e.to_string())?.to_string_lossy().replace('\\', "/");
    let stem = bo_path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let mut p = Proposal {
        contributor: name.to_owned(),
        base_version: base_version(&root),
        app_version: env!("CARGO_PKG_VERSION").into(),
        date: today(),
        ..Default::default()
    };
    p.files.push(zip::File { path: rel, data: std::fs::read(bo_path).map_err(|e| e.to_string())? });
    if let Ok(langs) = std::fs::read_dir(root.join("help")) {
        for lang in langs.flatten() {
            let page = lang.path().join("builds").join(format!("{stem}.md"));
            if let Ok(data) = std::fs::read(&page) {
                p.files.push(zip::File { path: format!("help/{}/builds/{stem}.md", lang.file_name().to_string_lossy()), data });
            }
        }
    }
    Ok(p)
}

/// What a proposal holds, for the confirmation before importing it.
pub fn describe(p: &Proposal, root: &Path) -> String {
    let mut out = format!("{}\n{}\n{} → {}\n\n", p.contributor, p.comment, p.base_version, base_version(root));
    for line in p.changes(root) {
        out += &line;
        out.push('\n');
    }
    out
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn base_version(root: &Path) -> String {
    std::fs::read_to_string(root.join("database.txt"))
        .ok()
        .and_then(|t| crate::database::Manifest::parse(&t).ok())
        .map(|m| m.version)
        .unwrap_or_default()
}

/// `--export-proposal <out.bop> --db <root> --name N [--contact C] [--comment C] <paths…>`.
/// Paths are relative to the database root; a missing one is listed as deleted.
pub fn export_cli(args: &[String]) -> i32 {
    let (Some(out), Some(root), Some(name)) = (args.first(), flag(args, "--db"), flag(args, "--name")) else {
        eprintln!("usage: --export-proposal <out.bop> --db <root> --name <name> [--contact c] [--comment c] <paths…>");
        return 2;
    };
    let root = Path::new(&root);
    let mut p = Proposal {
        contributor: name,
        contact: flag(args, "--contact").unwrap_or_default(),
        comment: flag(args, "--comment").unwrap_or_default(),
        base_version: base_version(root),
        app_version: env!("CARGO_PKG_VERSION").into(),
        date: today(),
        ..Default::default()
    };
    let mut skip = false;
    for a in &args[1..] {
        if skip {
            skip = false;
            continue;
        }
        if a.starts_with("--") {
            skip = true;
            continue;
        }
        let rel = a.replace('\\', "/");
        match std::fs::read(root.join(&rel)) {
            Ok(data) => p.files.push(zip::File { path: rel, data }),
            Err(_) => p.deleted.push(rel),
        }
    }
    match p.to_bytes().and_then(|b| std::fs::write(out, b).map_err(|e| e.to_string())) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

/// `--import-proposal <file.bop> --db <root> [--dry-run]`.
pub fn import_cli(args: &[String]) -> i32 {
    let (Some(file), Some(root)) = (args.first(), flag(args, "--db")) else {
        eprintln!("usage: --import-proposal <file.bop> --db <root> [--dry-run]");
        return 2;
    };
    let root = Path::new(&root);
    let p = match std::fs::read(file).map_err(|e| e.to_string()).and_then(|b| Proposal::from_bytes(&b)) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{file}: {e}");
            return 1;
        }
    };
    println!("contributor: {}", p.contributor);
    if !p.contact.is_empty() {
        println!("contact: {}", p.contact);
    }
    println!("comment: {}", p.comment);
    let current = base_version(root);
    println!("made against: {} (checkout: {current})", p.base_version);
    for line in p.changes(root) {
        println!("  {line}");
    }
    if args.iter().any(|a| a == "--dry-run") {
        return 0;
    }
    match p.apply(root) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BO: &str =
        "BuildOrderStudio build-order 1\ntitle = Test\nrace = Protoss\nmatchup = PvZ\n\n[steps]\n0:00    0      4/9     Probe\n";

    #[test]
    fn dates() {
        assert_eq!(civil_date(0), "1970-01-01");
        assert_eq!(civil_date(20_792), "2026-12-05");
    }

    #[test]
    fn paths() {
        assert!(allowed_path("builds/protoss/pvz/pvz-a.bo"));
        assert!(allowed_path("help/es/builds/pvz-a.md"));
        assert!(!allowed_path("builds/../x.bo"));
        assert!(!allowed_path("scripts/check.py"));
        assert!(!allowed_path("builds/human/pvz/a.bo"));
        assert!(!allowed_path(".github/workflows/x.yml"));
    }

    #[test]
    fn round_trip_credits_the_contributor() {
        let p = Proposal {
            contributor: "Ana".into(),
            comment: "faster gate".into(),
            base_version: "2026.12.05".into(),
            date: "2026-12-05".into(),
            files: vec![
                zip::File { path: "builds/protoss/pvz/pvz-a.bo".into(), data: BO.as_bytes().to_vec() },
                zip::File { path: "help/en/builds/pvz-a.md".into(), data: b"# A\n".to_vec() },
            ],
            deleted: vec!["builds/protoss/pvz/pvz-old.bo".into()],
            ..Default::default()
        };
        let back = Proposal::from_bytes(&p.to_bytes().unwrap()).unwrap();
        assert_eq!(back.contributor, "Ana");
        assert_eq!(back.deleted, p.deleted);
        assert_eq!(back.files.len(), 2);
        let bo = bo::BoFile::parse(std::str::from_utf8(&back.files[0].data).unwrap()).unwrap();
        assert_eq!(bo.contributors()[0].name, "Ana");
    }

    #[test]
    fn rejects_foreign_files() {
        let bytes = zip::write(&[
            zip::File { path: "proposal.txt".into(), data: b"BuildOrderStudio proposal 1\ncontributor = X\n".to_vec() },
            zip::File { path: ".github/workflows/evil.yml".into(), data: b"x".to_vec() },
        ]);
        assert!(Proposal::from_bytes(&bytes).is_err());
        let no_header = zip::write(&[zip::File { path: "help/en/builds/a.md".into(), data: b"x".to_vec() }]);
        assert!(Proposal::from_bytes(&no_header).is_err());
    }
}
