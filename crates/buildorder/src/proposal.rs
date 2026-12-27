//! Proposal files (`.bop`): changes to the official database packed in a zip,
//! for contributors without GitHub.
//!
//! The archive holds `proposal.txt` (who, why, against which release), an
//! optional `deleted.txt` (one repository path per line) and every changed file
//! at its repository path: `builds/<race>/<matchup>/<id>.bo` or
//! `help/<lang>/builds/<id>.md`. Nothing else is accepted.

use std::fmt;
use std::fmt::Write as _;

use support::zip;

use crate::bo;

const MAGIC: &str = "BuildOrderStudio proposal";
const VERSION: u32 = 1;
/// The file that says who, why and against which release.
const HEADER: &str = "proposal.txt";
/// The file that lists what is taken out.
const DELETED: &str = "deleted.txt";

/// Changes to the official database, and who proposes them.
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
    /// The version of the application that packed it.
    pub app_version: String,
    /// When, as `YYYY-MM-DD`.
    pub date: String,
    /// The files added or changed, at their repository paths.
    pub files: Vec<zip::File>,
    /// Repository paths of the files taken out.
    pub deleted: Vec<String>,
}

/// Why a proposal could not be packed or read.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Not a zip archive, or a damaged one.
    Archive(zip::ReadError),
    /// `proposal.txt` is not one.
    NotProposal,
    /// Made by a newer version of the format.
    NewerVersion(u32),
    /// The archive has no `proposal.txt`.
    NoHeader,
    /// `proposal.txt` names no contributor.
    NoContributor,
    /// A file outside the folders a proposal may change.
    ForeignPath(String),
    /// A file that is not UTF-8 text.
    NotText(String),
    /// A build order that cannot be read.
    BuildOrder {
        /// Its path.
        path: String,
        /// What is wrong in it.
        error: bo::Error,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Archive(error) => error.fmt(f),
            Error::NotProposal => f.write_str("not a proposal"),
            Error::NewerVersion(version) => write!(f, "made by a newer version (format {version})"),
            Error::NoHeader => f.write_str("proposal.txt is missing"),
            Error::NoContributor => f.write_str("proposal.txt names no contributor"),
            Error::ForeignPath(path) => write!(f, "{path}: not a database path"),
            Error::NotText(path) => write!(f, "{path}: not UTF-8"),
            Error::BuildOrder { path, error } => write!(f, "{path}: {error}"),
        }
    }
}

impl std::error::Error for Error {}

/// A path the proposal may touch.
pub fn allowed_path(path: &str) -> bool {
    if !zip::safe_path(path) {
        return false;
    }
    let parts: Vec<&str> = path.split('/').collect();
    match parts.as_slice() {
        ["builds", race, matchup, file] => ["protoss", "terran", "zerg"].contains(race) && matchup.len() == 3 && has_stem(file, ".bo"),
        ["help", lang, "builds", file] => !lang.is_empty() && has_stem(file, ".md"),
        _ => false,
    }
}

/// A file name with this extension and something before it.
fn has_stem(file: &str, extension: &str) -> bool {
    file.strip_suffix(extension).is_some_and(|stem| !stem.is_empty())
}

/// The file is a build order, by its name.
fn is_build_order(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, extension)| extension == bo::EXTENSION)
}

impl Proposal {
    /// Packs the proposal. Every build order that does not credit the
    /// contributor yet gets a `contributor` line.
    ///
    /// # Errors
    ///
    /// An [`Error`] if one of its files is not one a proposal may hold.
    pub fn to_bytes(&self) -> Result<Vec<u8>, Error> {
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
                let _ = writeln!(text, "{k} = {}", one_line(v));
            }
        }
        out.push(zip::File { path: HEADER.into(), data: text.into_bytes() });
        if !self.deleted.is_empty() {
            out.push(zip::File { path: DELETED.into(), data: (self.deleted.join("\n") + "\n").into_bytes() });
        }
        for f in &self.files {
            if !allowed_path(&f.path) {
                return Err(Error::ForeignPath(f.path.clone()));
            }
            let mut data = f.data.clone();
            if is_build_order(&f.path) {
                let text = String::from_utf8(data).map_err(|_| Error::NotText(f.path.clone()))?;
                let mut file = bo::BoFile::parse(&text).map_err(|error| Error::BuildOrder { path: f.path.clone(), error })?;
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
    ///
    /// # Errors
    ///
    /// An [`Error`] if it is not a proposal, or it holds anything a proposal
    /// may not.
    pub fn from_bytes(bytes: &[u8]) -> Result<Proposal, Error> {
        let mut p = Proposal::default();
        let mut seen_header = false;
        for file in zip::read(bytes).map_err(Error::Archive)? {
            match file.path.as_str() {
                HEADER => {
                    p.read_header(&String::from_utf8_lossy(&file.data))?;
                    seen_header = true;
                }
                DELETED => {
                    for line in String::from_utf8_lossy(&file.data).lines().map(str::trim).filter(|l| !l.is_empty()) {
                        if !allowed_path(line) {
                            return Err(Error::ForeignPath(line.to_owned()));
                        }
                        p.deleted.push(line.to_owned());
                    }
                }
                // A folder.
                path if path.ends_with('/') => {}
                path => {
                    check_file(path, &file.data)?;
                    p.files.push(file);
                }
            }
        }
        if !seen_header {
            return Err(Error::NoHeader);
        }
        if p.contributor.is_empty() {
            return Err(Error::NoContributor);
        }
        Ok(p)
    }

    /// Takes the fields of `proposal.txt`.
    fn read_header(&mut self, text: &str) -> Result<(), Error> {
        let mut lines = text.trim_start_matches('\u{feff}').lines();
        let first = lines.next().unwrap_or("").trim();
        let version: u32 = first.strip_prefix(MAGIC).and_then(|v| v.trim().parse().ok()).ok_or(Error::NotProposal)?;
        if version > VERSION {
            return Err(Error::NewerVersion(version));
        }
        for (key, value) in lines.filter_map(|l| l.split_once('=')) {
            let value = value.trim().to_owned();
            match key.trim() {
                "contributor" => self.contributor = value,
                "contact" => self.contact = value,
                "comment" => self.comment = value,
                "base-version" => self.base_version = value,
                "app-version" => self.app_version = value,
                "date" => self.date = value,
                _ => {}
            }
        }
        Ok(())
    }
}

/// Checks a file of a proposal: its place and, for a build order, its text.
fn check_file(path: &str, data: &[u8]) -> Result<(), Error> {
    if !allowed_path(path) {
        return Err(Error::ForeignPath(path.to_owned()));
    }
    let text = std::str::from_utf8(data).map_err(|_| Error::NotText(path.to_owned()))?;
    if is_build_order(path) {
        bo::BoFile::parse(text).map_err(|error| Error::BuildOrder { path: path.to_owned(), error })?;
    }
    Ok(())
}

fn one_line(s: &str) -> String {
    s.replace(['\r', '\n'], " ").trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const BO: &str =
        "BuildOrderStudio build-order 1\ntitle = Test\nrace = Protoss\nmatchup = PvZ\n\n[steps]\n0:00    0      4/9     Probe\n";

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
