//! Proposals and a copy of the official database on disk: packing a build
//! order of it, and applying a proposal to it.

use std::path::{Path, PathBuf};
use std::{fmt, io};

use buildorder::proposal::{self, Proposal};
use support::zip;

use crate::database::{BUILDS, MANIFEST, Manifest};

/// Why a build order could not be packed.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The build order is not inside a copy of the database.
    OutsideDatabase,
    /// Its files cannot go in a proposal.
    Proposal(proposal::Error),
    /// A file could not be read or written.
    Io(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::OutsideDatabase => f.write_str("the build order is not inside a copy of the database"),
            Error::Proposal(error) => error.fmt(f),
            Error::Io(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::OutsideDatabase => None,
            Error::Proposal(error) => Some(error),
            Error::Io(error) => Some(error),
        }
    }
}

impl From<proposal::Error> for Error {
    fn from(error: proposal::Error) -> Self {
        Error::Proposal(error)
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Error::Io(error)
    }
}

/// What applying a proposal to a database checkout would do, one line per file.
pub fn changes(proposal: &Proposal, root: &Path) -> Vec<String> {
    let mut out = vec![];
    for f in &proposal.files {
        let old = std::fs::read(root.join(&f.path)).ok();
        out.push(match old {
            None => format!("new      {}", f.path),
            Some(o) if o == f.data => format!("same     {}", f.path),
            Some(_) => format!("changed  {}", f.path),
        });
    }
    out.extend(proposal.deleted.iter().map(|d| format!("deleted  {d}")));
    out
}

/// Writes the files of a proposal into a database checkout.
///
/// # Errors
///
/// If a file cannot be written or removed.
pub fn apply(proposal: &Proposal, root: &Path) -> io::Result<()> {
    for f in &proposal.files {
        let path = root.join(&f.path);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, &f.data)?;
    }
    for d in &proposal.deleted {
        let path = root.join(d);
        if path.exists() {
            std::fs::remove_file(path)?;
        }
    }
    Ok(())
}

/// The database checkout a file belongs to: the nearest folder above it with
/// a `database.txt` and a `builds` folder.
pub fn database_root(path: &Path) -> Option<PathBuf> {
    path.ancestors().skip(1).find(|d| d.join(MANIFEST).is_file() && d.join(BUILDS).is_dir()).map(Path::to_path_buf)
}

/// Name to credit when the app exports a proposal: the Windows user name
/// until the editor has a field for it.
pub fn default_contributor() -> String {
    std::env::var("USERNAME").unwrap_or_default()
}

/// Packs one build order of a database checkout, with its help pages in every
/// language, into a proposal file. Returns the number of files packed.
///
/// # Errors
///
/// An [`Error`] if the build order is not in a checkout, or a file cannot be
/// read or written.
pub fn export_build_order(bo_path: &Path, out: &Path, name: &str) -> Result<usize, Error> {
    let p = build_order_proposal(bo_path, name)?;
    let n = p.files.len();
    std::fs::write(out, p.to_bytes()?)?;
    Ok(n)
}

/// One build order of a database checkout with its help pages in every
/// language, as a proposal.
///
/// # Errors
///
/// An [`Error`] if the build order is not in a checkout or cannot be read.
pub fn build_order_proposal(bo_path: &Path, name: &str) -> Result<Proposal, Error> {
    let root = database_root(bo_path).ok_or(Error::OutsideDatabase)?;
    let rel = bo_path.strip_prefix(&root).unwrap_or(bo_path).to_string_lossy().replace('\\', "/");
    let stem = bo_path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let mut p = Proposal {
        contributor: name.to_owned(),
        base_version: base_version(&root),
        app_version: env!("CARGO_PKG_VERSION").into(),
        date: today(),
        ..Default::default()
    };
    p.files.push(zip::File { path: rel, data: std::fs::read(bo_path)? });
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
    for line in changes(p, root) {
        out += &line;
        out.push('\n');
    }
    out
}

/// Release of a database checkout, empty if its manifest cannot be read.
pub fn base_version(root: &Path) -> String {
    std::fs::read_to_string(root.join(MANIFEST)).ok().and_then(|t| Manifest::parse(&t).ok()).map(|m| m.version).unwrap_or_default()
}

/// Today as `YYYY-MM-DD` (UTC).
pub fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    civil_date(secs / 86_400)
}

/// Days since 1970-01-01 as `YYYY-MM-DD` (Howard Hinnant's algorithm).
fn civil_date(days: u64) -> String {
    let z = days.cast_signed() + 719_468;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(civil_date(0), "1970-01-01");
        assert_eq!(civil_date(20_792), "2026-12-05");
    }
}
