//! The files a study keeps in its own folder: copying them in and putting each
//! one in the folder the study says.

use std::io;
use std::path::Path;

use buildorder::bo;
use buildorder::study::{Entry, Kind, Study};

/// Adds a build order to a folder by copying it into that folder of the
/// study on disk (a free name is chosen if one is taken). Returns the entry.
///
/// # Errors
///
/// If the file cannot be read or written.
pub fn add_copy(study: &mut Study, study_file: &Path, folder: &str, source: &Path) -> io::Result<Entry> {
    let data = std::fs::read(source)?;
    let stem = source.file_stem().and_then(|s| s.to_str()).unwrap_or("build order");
    let ext = source.extension().and_then(|s| s.to_str()).unwrap_or(bo::EXTENSION);
    add_new(study, study_file, folder, stem, ext, &data)
}

/// Adds a new file to a folder, written with `data`. Returns the entry.
///
/// # Errors
///
/// If it cannot be written.
pub fn add_new(study: &mut Study, study_file: &Path, folder: &str, stem: &str, ext: &str, data: &[u8]) -> io::Result<Entry> {
    let dir = Study::folder_dir(study_file, folder);
    std::fs::create_dir_all(&dir)?;
    let name = free_name(&dir, stem, ext);
    std::fs::write(dir.join(&name), data)?;
    let kind = if ext.eq_ignore_ascii_case("rep") { Kind::Replay } else { Kind::BuildOrder };
    let entry = Entry { kind, path: Study::entry_path(study_file, folder, &name) };
    study.folder_mut(folder).entries.push(entry.clone());
    Ok(entry)
}

/// Makes the folders real: each folder of the study exists on disk, and
/// each file copied into the study sits in its folder's directory (files
/// of studies made before, all in the top directory, are moved there).
///
/// # Errors
///
/// If a folder cannot be made or a file cannot be moved.
pub fn organize(study: &mut Study, study_file: &Path) -> io::Result<()> {
    for k in 0..study.folders.len() {
        let path = study.folders[k].path.clone();
        std::fs::create_dir_all(Study::folder_dir(study_file, &path))?;
        for e in &mut study.folders[k].entries {
            if !Study::is_own(study_file, e) {
                continue;
            }
            let name = e.path.rsplit('/').next().unwrap_or_default().to_owned();
            let want = Study::entry_path(study_file, &path, &name);
            if e.path == want {
                continue;
            }
            let from = Study::resolve(study_file, e);
            if !from.exists() {
                continue;
            }
            let dir = Study::folder_dir(study_file, &path);
            let stem = from.file_stem().and_then(|s| s.to_str()).unwrap_or("build order").to_owned();
            let ext = from.extension().and_then(|s| s.to_str()).unwrap_or(bo::EXTENSION).to_owned();
            let free = free_name(&dir, &stem, &ext);
            std::fs::rename(&from, dir.join(&free))?;
            e.path = Study::entry_path(study_file, &path, &free);
        }
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;
    use replay::header::Race;

    #[test]
    fn copies_and_links() {
        let dir = std::env::temp_dir().join(format!("buildorderstudio-study-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Build orders")).unwrap();
        let src = dir.join("Build orders").join("Forge FE.bo");
        std::fs::write(&src, "BuildOrderStudio build-order 1\n").unwrap();
        let file = dir.join("Studies").join("PvZ.bos");
        let mut s = Study::new("PvZ", Some(Race::Protoss));
        let a = add_copy(&mut s, &file, "Openings", &src).unwrap();
        let b = add_copy(&mut s, &file, "Openings", &src).unwrap();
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
        organize(&mut s, &file).unwrap();
        let moved = &s.folders.iter().find(|f| f.path == "Games").unwrap().entries[0];
        assert_eq!(moved.path, "PvZ/Games/game.bo");
        assert!(Study::resolve(&file, moved).exists());
        assert!(Study::folder_dir(&file, "Openings").is_dir());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
