//! The official database (github.com/cketiel/buildorderbase): finding its
//! latest release, downloading it, checking its SHA-256 and installing it in
//! `%APPDATA%\Build Order Studio\Databases\buildorderbase`. Nothing is sent but the
//! requests themselves, and only when the user asks.

use std::path::{Path, PathBuf};

use support::{sha256, zip};

use crate::platform::net;

pub const REPO: &str = "cketiel/buildorderbase";
const LATEST: &str = "https://api.github.com/repos/cketiel/buildorderbase/releases/latest";

/// The latest published release.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    /// `2026.12.04` (the tag without its `v`).
    pub version: String,
    pub zip_url: String,
    pub sha_url: String,
}

/// Value of the first `"key": "value"` string in a JSON text, from `from` on.
fn json_str(text: &str, key: &str, from: usize) -> Option<(String, usize)> {
    let pat = format!("\"{key}\"");
    let at = from + text[from..].find(&pat)? + pat.len();
    let rest = &text[at..];
    let open = rest.find('"')?;
    let colon = rest[..open].trim();
    if colon != ":" {
        return json_str(text, key, at);
    }
    let body = &rest[open + 1..];
    let mut out = String::new();
    let mut chars = body.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Some((out, at + open + 1 + i)),
            '\\' => match chars.next()?.1 {
                'n' => out.push('\n'),
                '/' => out.push('/'),
                c => out.push(c),
            },
            c => out.push(c),
        }
    }
    None
}

/// Reads the GitHub API's answer about the latest release.
pub fn parse_release(json: &str) -> Option<Release> {
    let (tag, _) = json_str(json, "tag_name", 0)?;
    let mut zip_url = None;
    let mut sha_url = None;
    let mut at = 0;
    while let Some((url, end)) = json_str(json, "browser_download_url", at) {
        if url.ends_with(".zip") {
            zip_url = Some(url);
        } else if url.ends_with(".zip.sha256") {
            sha_url = Some(url);
        }
        at = end;
    }
    Some(Release { version: tag.trim_start_matches('v').to_owned(), zip_url: zip_url?, sha_url: sha_url? })
}

/// Asks GitHub for the latest release.
pub fn latest() -> Result<Release, String> {
    let body = net::get(LATEST, "application/vnd.github+json").map_err(|e| {
        // No release yet answers 404.
        if e == "HTTP 404" { crate::strings::tr().db_no_release.to_owned() } else { e }
    })?;
    parse_release(&String::from_utf8_lossy(&body)).ok_or_else(|| crate::strings::tr().db_no_release.to_owned())
}

/// Checks a release archive against its `.sha256` file and unpacks it into
/// `dest`, replacing what was there. The archive holds one top folder
/// (`buildorderbase-<version>/`), which is dropped.
pub fn install(archive: &[u8], sha_file: &str, dest: &Path) -> Result<usize, String> {
    let t = crate::strings::tr();
    let expected = sha_file.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
    if expected.len() != 64 || sha256::hex(archive) != expected {
        return Err(t.db_bad_checksum.into());
    }
    let files = zip::read(archive).ok_or(t.db_bad_archive)?;
    let top = files.first().and_then(|f| f.path.split_once('/')).map(|(t, _)| format!("{t}/")).unwrap_or_default();
    if !files.iter().any(|f| f.path == format!("{top}{}", buildorder::database::MANIFEST)) {
        return Err(t.db_bad_archive.into());
    }
    // Unpacked next to the destination first, so a failure leaves the old one.
    let tmp = dest.with_extension("new");
    let _ = std::fs::remove_dir_all(&tmp);
    for f in &files {
        let rel = f.path.strip_prefix(&top).unwrap_or(&f.path);
        if !zip::safe_path(rel) {
            return Err(t.db_bad_archive.into());
        }
        let path = tmp.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(&path, &f.data).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::remove_dir_all(dest);
    std::fs::rename(&tmp, dest).map_err(|e| e.to_string())?;
    Ok(files.len())
}

/// Downloads and installs a release. Runs on a background thread.
pub fn download(release: &Release, dest: &Path) -> Result<(), String> {
    let sha = net::get(&release.sha_url, "application/octet-stream")?;
    let archive = net::get(&release.zip_url, "application/octet-stream")?;
    install(&archive, &String::from_utf8_lossy(&sha), dest).map(|_| ())
}

/// Where the official database is installed.
pub fn dir() -> PathBuf {
    crate::settings::data_dir().join("Databases").join("buildorderbase")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_latest_release() {
        let json = r#"{"url":"x","tag_name":"v2026.12.04","name":"Build orders v2026.12.04","assets":[
            {"name":"buildorderbase-2026.12.04.zip.sha256","browser_download_url":"https://github.com/cketiel/buildorderbase/releases/download/v2026.12.04/buildorderbase-2026.12.04.zip.sha256"},
            {"name":"buildorderbase-2026.12.04.zip","browser_download_url":"https://github.com/cketiel/buildorderbase/releases/download/v2026.12.04/buildorderbase-2026.12.04.zip"}]}"#;
        let r = parse_release(json).unwrap();
        assert_eq!(r.version, "2026.12.04");
        assert!(r.zip_url.ends_with("2026.12.04.zip"));
        assert!(r.sha_url.ends_with(".zip.sha256"));
        assert!(parse_release(r#"{"message":"Not Found"}"#).is_none());
    }

    #[test]
    fn installs_a_checked_archive() {
        let files = vec![
            zip::File {
                path: "buildorderbase-2026.12.04/database.txt".into(),
                data: b"BuildOrderBase database 1\nversion = 2026.12.04\n".to_vec(),
            },
            zip::File {
                path: "buildorderbase-2026.12.04/builds/zerg/zvp/zvp-9-pool.bo".into(),
                data: b"BuildOrderStudio build-order 1\n".to_vec(),
            },
        ];
        let archive = zip::write(&files);
        let sha = format!("{}  buildorderbase-2026.12.04.zip\n", sha256::hex(&archive));
        let dest = std::env::temp_dir().join(format!("buildorderstudio-official-{}", std::process::id()));
        assert_eq!(install(&archive, &sha, &dest), Ok(2));
        assert!(dest.join("builds/zerg/zvp/zvp-9-pool.bo").exists());
        assert!(install(&archive, "0000  x.zip", &dest).is_err());
        let db = buildorder::database::Database::load(&dest).unwrap();
        assert_eq!(db.manifest.version, "2026.12.04");
        let _ = std::fs::remove_dir_all(&dest);
    }
}

#[cfg(test)]
mod online {
    /// Asks GitHub for real (only with BUILDORDERSTUDIO_ONLINE set).
    #[test]
    fn latest_release_answers() {
        if std::env::var_os("BUILDORDERSTUDIO_ONLINE").is_none() {
            return;
        }
        match super::latest() {
            Ok(r) => println!("latest: {r:?}"),
            Err(e) => println!("error: {e}"),
        }
        let body = crate::platform::net::get("https://api.github.com/repos/cketiel/buildorderbase", "application/vnd.github+json").unwrap();
        assert!(String::from_utf8_lossy(&body).contains("buildorderbase"));
    }
}
