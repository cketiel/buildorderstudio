//! Tools for a clone of the official database (maintainer mode): change a
//! build order's id everywhere it is named, and list missing help pages.

use std::path::{Path, PathBuf};
use std::{fmt, io};

use buildorder::bo;

use crate::database::BUILDS;
use crate::files::files_with_extension;

/// Keys whose value is the id of another build order.
const LINK_KEYS: [&str; 4] = ["counters", "counters-soft", "main-vs", "parent"];

/// Why an id could not be changed.
#[derive(Debug)]
#[non_exhaustive]
pub enum RenameIdError {
    /// No build order has the old id.
    UnknownBuildOrder(String),
    /// The new id is taken.
    AlreadyExists(String),
    /// The new id names another matchup.
    MatchupChanged {
        /// The id it has.
        old: String,
        /// The id asked for.
        new: String,
    },
    /// A file could not be read or written.
    Io(io::Error),
}

impl fmt::Display for RenameIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RenameIdError::UnknownBuildOrder(id) => write!(f, "no build order {id}"),
            RenameIdError::AlreadyExists(id) => write!(f, "{id} already exists"),
            RenameIdError::MatchupChanged { old, new } => write!(f, "{new} must keep the matchup prefix of {old}"),
            RenameIdError::Io(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for RenameIdError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            RenameIdError::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for RenameIdError {
    fn from(error: io::Error) -> Self {
        RenameIdError::Io(error)
    }
}

/// Every build order of a database checkout.
pub fn build_orders(root: &Path) -> Vec<PathBuf> {
    files_with_extension(&root.join(BUILDS), bo::EXTENSION)
}

/// A header line `key = old` rewritten to `key = new`, if it is one.
fn relink(line: &str, keys: &[&str], old: &str, new: &str) -> Option<String> {
    let (k, v) = line.split_once('=')?;
    (keys.contains(&k.trim()) && v.trim() == old).then(|| format!("{} = {new}", k.trim()))
}

/// Changes a build order's id: the `id` key, its file name, its help pages in
/// every language and every `counters`, `counters-soft` and `parent` that
/// names it. Returns the files written or renamed.
///
/// # Errors
///
/// A [`RenameIdError`] if the ids do not allow it (nothing is changed), or a
/// file cannot be read or written.
pub fn rename_id(root: &Path, old: &str, new: &str) -> Result<Vec<String>, RenameIdError> {
    let files = build_orders(root);
    let source = files
        .iter()
        .find(|p| p.file_stem().is_some_and(|s| s == old))
        .ok_or_else(|| RenameIdError::UnknownBuildOrder(old.to_owned()))?
        .clone();
    if files.iter().any(|p| p.file_stem().is_some_and(|s| s == new)) {
        return Err(RenameIdError::AlreadyExists(new.to_owned()));
    }
    if !new.starts_with(&old[..=old.find('-').unwrap_or(0)]) {
        return Err(RenameIdError::MatchupChanged { old: old.to_owned(), new: new.to_owned() });
    }
    let mut changed = vec![];
    let rel = |p: &Path| p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/");
    for path in &files {
        let text = std::fs::read_to_string(path)?;
        let mut in_header = true;
        let mut touched = false;
        let lines: Vec<String> = text
            .lines()
            .enumerate()
            .map(|(i, line)| {
                if i > 0 && line.trim_start().starts_with('[') {
                    in_header = false;
                }
                if !in_header {
                    return line.to_owned();
                }
                let keys: &[&str] = if *path == source { &["id", "counters", "counters-soft", "main-vs", "parent"] } else { &LINK_KEYS };
                match relink(line, keys, old, new) {
                    Some(l) => {
                        touched = true;
                        l
                    }
                    None => line.to_owned(),
                }
            })
            .collect();
        if touched {
            let mut out = lines.join("\n");
            if text.ends_with('\n') {
                out.push('\n');
            }
            std::fs::write(path, out)?;
            changed.push(rel(path));
        }
    }
    let target = source.with_file_name(format!("{new}.bo"));
    std::fs::rename(&source, &target)?;
    changed.push(rel(&target));
    if let Ok(langs) = std::fs::read_dir(root.join("help")) {
        for lang in langs.flatten() {
            let page = lang.path().join("builds").join(format!("{old}.md"));
            if page.exists() {
                let to = page.with_file_name(format!("{new}.md"));
                std::fs::rename(&page, &to)?;
                changed.push(rel(&to));
            }
        }
    }
    Ok(changed)
}

/// Build orders without a help page, per language folder under `help/`.
pub fn missing_help(root: &Path) -> Vec<(String, Vec<String>)> {
    let ids: Vec<String> = build_orders(root).iter().filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned())).collect();
    let mut out = vec![];
    let Ok(langs) = std::fs::read_dir(root.join("help")) else { return out };
    let mut langs: Vec<PathBuf> = langs.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    langs.sort();
    for lang in langs {
        let missing: Vec<String> = ids.iter().filter(|id| !lang.join("builds").join(format!("{id}.md")).exists()).cloned().collect();
        out.push((lang.file_name().unwrap_or_default().to_string_lossy().into_owned(), missing));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    #[test]
    fn rename_follows_every_link() {
        let root = std::env::temp_dir().join(format!("bos-maint-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        write(&root, "builds/protoss/pvz/pvz-a.bo", "BuildOrderStudio build-order 1\nid = pvz-a\ntitle = A\n\n[steps]\n# id = pvz-a\n");
        write(
            &root,
            "builds/zerg/zvp/zvp-b.bo",
            "BuildOrderStudio build-order 1\nid = zvp-b\ncounters = pvz-a\ncounters = pvz-x\n\n[steps]\n",
        );
        write(&root, "help/en/builds/pvz-a.md", "# A\n");
        write(&root, "help/es/builds/zvp-b.md", "# B\n");
        let changed = rename_id(&root, "pvz-a", "pvz-new").unwrap();
        assert!(changed.contains(&"builds/protoss/pvz/pvz-new.bo".to_owned()));
        assert!(changed.contains(&"help/en/builds/pvz-new.md".to_owned()));
        let a = std::fs::read_to_string(root.join("builds/protoss/pvz/pvz-new.bo")).unwrap();
        assert!(a.contains("id = pvz-new\n") && a.contains("# id = pvz-a"));
        let b = std::fs::read_to_string(root.join("builds/zerg/zvp/zvp-b.bo")).unwrap();
        assert!(b.contains("counters = pvz-new\ncounters = pvz-x"));
        assert!(rename_id(&root, "pvz-new", "zvp-b").is_err());
        let missing = missing_help(&root);
        assert_eq!(missing, vec![("en".into(), vec!["zvp-b".into()]), ("es".into(), vec!["pvz-new".into()])]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
