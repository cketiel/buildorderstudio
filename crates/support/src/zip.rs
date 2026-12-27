//! Zip archives, as far as Build Order Studio needs them: reading the official
//! database release and `.bosz` studies, and writing `.bosz`. Entries are
//! stored or deflated (with `miniz_oxide`, already a dependency); no
//! encryption, no Zip64.

/// A file in an archive: its path (always with `/`) and its contents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    /// Path inside the archive.
    pub path: String,
    /// Contents, decompressed.
    pub data: Vec<u8>,
}

/// The bytes are not a zip archive this reader understands, or a file in it is damaged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadError;

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("damaged or unsupported zip archive")
    }
}

impl std::error::Error for ReadError {}

/// First bytes of each file in the archive.
const LOCAL_HEADER: u32 = 0x0403_4b50;
/// First bytes of each entry of the central directory.
const CENTRAL_HEADER: u32 = 0x0201_4b50;
/// First bytes of the end of the central directory.
const END_OF_DIRECTORY: u32 = 0x0605_4b50;
/// Compression methods.
const STORED: u16 = 0;
const DEFLATED: u16 = 8;

/// CRC-32 (IEEE), as zip uses it.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

/// Reads every file of an archive (folders are left out).
///
/// # Errors
///
/// [`ReadError`] if it is not a zip file this reader understands or a file is damaged.
pub fn read(bytes: &[u8]) -> Result<Vec<File>, ReadError> {
    read_files(bytes).ok_or(ReadError)
}

fn read_files(bytes: &[u8]) -> Option<Vec<File>> {
    // End of central directory: the last "PK\5\6" signature.
    let end = (0..bytes.len().saturating_sub(21)).rev().find(|&i| u32_at(bytes, i) == Some(END_OF_DIRECTORY))?;
    let count = u16_at(bytes, end + 10)? as usize;
    let mut at = u32_at(bytes, end + 16)? as usize;
    let mut files = Vec::with_capacity(count);
    for _ in 0..count {
        if u32_at(bytes, at)? != CENTRAL_HEADER {
            return None;
        }
        let method = u16_at(bytes, at + 10)?;
        let crc = u32_at(bytes, at + 16)?;
        let packed = u32_at(bytes, at + 20)? as usize;
        let size = u32_at(bytes, at + 24)? as usize;
        let name_len = u16_at(bytes, at + 28)? as usize;
        let extra_len = u16_at(bytes, at + 30)? as usize;
        let comment_len = u16_at(bytes, at + 32)? as usize;
        let local = u32_at(bytes, at + 42)? as usize;
        let name = bytes.get(at + 46..at + 46 + name_len)?;
        // The flags say whether the name is UTF-8; without it, it is ASCII in practice.
        let path = String::from_utf8_lossy(name).replace('\\', "/");
        at += 46 + name_len + extra_len + comment_len;
        if path.ends_with('/') {
            continue;
        }
        if u32_at(bytes, local)? != LOCAL_HEADER {
            return None;
        }
        let start = local + 30 + u16_at(bytes, local + 26)? as usize + u16_at(bytes, local + 28)? as usize;
        let raw = bytes.get(start..start + packed)?;
        let data = match method {
            STORED => raw.to_vec(),
            DEFLATED => miniz_oxide::inflate::decompress_to_vec_with_limit(raw, size.max(1) * 2 + 64).ok()?,
            _ => return None,
        };
        if data.len() != size || crc32(&data) != crc {
            return None;
        }
        files.push(File { path, data });
    }
    Some(files)
}

/// Writes an archive with the files deflated (stored when that is smaller).
///
/// # Panics
///
/// If the archive passes the limits of the format without Zip64: 4 GB, 65,535 files or a path of 65,535 bytes.
pub fn write(files: &[File]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for f in files {
        let crc = crc32(&f.data);
        let deflated = miniz_oxide::deflate::compress_to_vec(&f.data, 6);
        let (method, body): (u16, &[u8]) = if deflated.len() < f.data.len() { (DEFLATED, &deflated) } else { (STORED, &f.data) };
        let name = f.path.as_bytes();
        let offset = size32(out.len());
        // Local header: version 2.0, UTF-8 names (bit 11), no date (1980-01-01).
        let mut common = Vec::new();
        common.extend_from_slice(&20u16.to_le_bytes());
        common.extend_from_slice(&0x0800u16.to_le_bytes());
        common.extend_from_slice(&method.to_le_bytes());
        common.extend_from_slice(&0u16.to_le_bytes());
        common.extend_from_slice(&0x0021u16.to_le_bytes());
        common.extend_from_slice(&crc.to_le_bytes());
        common.extend_from_slice(&size32(body.len()).to_le_bytes());
        common.extend_from_slice(&size32(f.data.len()).to_le_bytes());
        common.extend_from_slice(&size16(name.len()).to_le_bytes());
        common.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&LOCAL_HEADER.to_le_bytes());
        out.extend_from_slice(&common);
        out.extend_from_slice(name);
        out.extend_from_slice(body);
        central.extend_from_slice(&CENTRAL_HEADER.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&common);
        central.extend_from_slice(&[0; 6]); // comment length, disk, internal attributes
        central.extend_from_slice(&0u32.to_le_bytes()); // external attributes
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name);
    }
    let central_at = size32(out.len());
    out.extend_from_slice(&central);
    out.extend_from_slice(&END_OF_DIRECTORY.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&size16(files.len()).to_le_bytes());
    out.extend_from_slice(&size16(files.len()).to_le_bytes());
    out.extend_from_slice(&size32(central.len()).to_le_bytes());
    out.extend_from_slice(&central_at.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

fn size32(size: usize) -> u32 {
    u32::try_from(size).expect("a zip archive below 4 GB")
}

fn size16(size: usize) -> u16 {
    u16::try_from(size).expect("fewer than 65,536 files, and shorter paths")
}

/// Whether a path from an archive is safe to unpack below a folder: no
/// absolute paths, drive letters or `..`.
pub fn safe_path(path: &str) -> bool {
    !path.is_empty() && !path.starts_with('/') && !path.contains(':') && path.split('/').all(|p| p != ".." && !p.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_of_known_text() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    }

    #[test]
    fn reads_back_what_it_writes() {
        let files = vec![
            File { path: "PvZ.bos".into(), data: b"BuildOrderStudio study 1\ntitle = PvZ\n".to_vec() },
            File { path: "PvZ/Forge FE.bo".into(), data: "BuildOrderStudio build-order 1\n".repeat(50).into_bytes() },
            File { path: "empty.txt".into(), data: Vec::new() },
        ];
        let back = read(&write(&files)).unwrap();
        assert_eq!(back.len(), 3);
        for (a, b) in files.iter().zip(&back) {
            assert_eq!((&a.path, &a.data), (&b.path, &b.data));
        }
        assert!(read(b"not a zip").is_err());
    }

    #[test]
    fn rejects_paths_that_leave_the_folder() {
        assert!(safe_path("builds/zerg/zvp/x.bo"));
        for p in ["../x", "/x", "C:/x", "a//b", "a/../b"] {
            assert!(!safe_path(p), "{p}");
        }
    }

    /// Writes an archive for an outside tool to check, and reads one it made
    /// (paths in `BUILDORDERSTUDIO_ZIP_OUT` / `BUILDORDERSTUDIO_ZIP_IN`). Skipped without them.
    #[test]
    fn with_other_tools() {
        if let Some(out) = std::env::var_os("BUILDORDERSTUDIO_ZIP_OUT") {
            let files = vec![File { path: "PvZ/Forge FE.bo".into(), data: "BuildOrderStudio build-order 1\n".repeat(40).into_bytes() }];
            std::fs::write(out, write(&files)).unwrap();
        }
        if let Some(inp) = std::env::var_os("BUILDORDERSTUDIO_ZIP_IN") {
            let files = read(&std::fs::read(inp).unwrap()).expect("readable");
            assert!(files.iter().any(|f| f.path.ends_with("database.txt")));
        }
    }
}
