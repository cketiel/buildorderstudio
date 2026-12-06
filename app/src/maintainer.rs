//! Tools for a clone of the official database (maintainer mode): change a
//! build order's id everywhere it is named, and list missing help pages.

use std::path::{Path, PathBuf};

/// Keys whose value is the id of another build order.
const LINK_KEYS: [&str; 3] = ["counters", "counters-soft", "parent"];

fn bo_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            bo_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "bo") {
            out.push(p);
        }
    }
}

/// Every build order of a database checkout.
pub fn build_orders(root: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    bo_files(&root.join("builds"), &mut out);
    out.sort();
    out
}

/// A header line `key = old` rewritten to `key = new`, if it is one.
fn relink(line: &str, keys: &[&str], old: &str, new: &str) -> Option<String> {
    let (k, v) = line.split_once('=')?;
    (keys.contains(&k.trim()) && v.trim() == old).then(|| format!("{} = {new}", k.trim()))
}

/// Changes a build order's id: the `id` key, its file name, its help pages in
/// every language and every `counters`, `counters-soft` and `parent` that
/// names it. Returns the files written or renamed.
pub fn rename_id(root: &Path, old: &str, new: &str) -> Result<Vec<String>, String> {
    let files = build_orders(root);
    let source = files.iter().find(|p| p.file_stem().is_some_and(|s| s == old)).ok_or(format!("no build order {old}"))?.clone();
    if files.iter().any(|p| p.file_stem().is_some_and(|s| s == new)) {
        return Err(format!("{new} already exists"));
    }
    if !new.starts_with(&old[..old.find('-').unwrap_or(0) + 1]) {
        return Err(format!("{new} must keep the matchup prefix of {old}"));
    }
    let mut changed = vec![];
    let rel = |p: &Path| p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/");
    for path in &files {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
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
                let keys: &[&str] = if *path == source { &["id", "counters", "counters-soft", "parent"] } else { &LINK_KEYS };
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
            std::fs::write(path, out).map_err(|e| e.to_string())?;
            changed.push(rel(path));
        }
    }
    let target = source.with_file_name(format!("{new}.bo"));
    std::fs::rename(&source, &target).map_err(|e| e.to_string())?;
    changed.push(rel(&target));
    if let Ok(langs) = std::fs::read_dir(root.join("help")) {
        for lang in langs.flatten() {
            let page = lang.path().join("builds").join(format!("{old}.md"));
            if page.exists() {
                let to = page.with_file_name(format!("{new}.md"));
                std::fs::rename(&page, &to).map_err(|e| e.to_string())?;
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

/// `--rename-id <old> <new> --db <root>`.
pub fn rename_cli(args: &[String]) -> i32 {
    let root = args.iter().position(|a| a == "--db").and_then(|i| args.get(i + 1));
    let (Some(old), Some(new), Some(root)) = (args.first(), args.get(1), root) else {
        eprintln!("usage: --rename-id <old> <new> --db <root>");
        return 2;
    };
    match rename_id(Path::new(root), old, new) {
        Ok(files) => {
            files.iter().for_each(|f| println!("{f}"));
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

/// `--missing-help --db <root>`.
pub fn missing_help_cli(args: &[String]) -> i32 {
    let Some(root) = args.iter().position(|a| a == "--db").and_then(|i| args.get(i + 1)) else {
        eprintln!("usage: --missing-help --db <root>");
        return 2;
    };
    let mut total = 0;
    for (lang, ids) in missing_help(Path::new(root)) {
        println!("{lang}: {} missing", ids.len());
        ids.iter().for_each(|id| println!("  {id}"));
        total += ids.len();
    }
    i32::from(total > 0)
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
