//! CASC storage of StarCraft: Remastered (`docs/engine/formats/casc.md`).
//!
//! A file is found in six steps: `.build.info` → build configuration → ROOT (path → content key) →
//! ENCODING (content key → encoded key) → index files (encoded key → data file, offset, size) → BLTE
//! decoding. The storage is opened read-only and never written to (FMT-CASC-050).

use crate::{Error, Result, md5};
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Where StarCraft is installed by default.
pub const DEFAULT_INSTALLATION: &str = r"C:\Program Files (x86)\StarCraft";

/// Content key: the MD5 of a file's content.
pub type ContentKey = [u8; 16];

/// Encoded key: names a file as it is stored, compressed.
type EncodedKey = [u8; 16];

/// The first bytes of an encoded key, as the index files keep it.
type IndexKey = [u8; INDEX_KEY_LEN];

/// Bytes of an encoded key kept in the index files.
const INDEX_KEY_LEN: usize = 9;
/// The only revision of the index files this reader knows.
const INDEX_REVISION: u16 = 7;
/// Bytes before the BLTE data of each stored file (FMT-CASC-040).
const DATA_ENTRY_HEADER: usize = 30;
/// Bytes of a content or encoded key.
const KEY_LEN: usize = 16;

/// A file in ENCODING: where its content is and how large it is.
struct EncodedFile {
    key: EncodedKey,
    size: u64,
}

/// The active line of `.build.info`.
struct BuildInfo {
    key: String,
    version: String,
}

/// Where an encoded file lies in the data files.
#[derive(Debug, Clone, Copy)]
struct Span {
    archive: u32,
    offset: u64,
    size: u32,
}

/// An opened CASC storage.
pub struct Storage {
    data_dir: PathBuf,
    /// The active build key, used as the game version (FMT-CASC-051).
    pub build_key: String,
    /// The game version named by `.build.info`, such as `1.23.10.13515`.
    pub version: String,
    index: HashMap<IndexKey, Span>,
    encoding: HashMap<ContentKey, EncodedFile>,
    root: HashMap<String, ContentKey>,
}

fn hex_to_bytes<const N: usize>(s: &str) -> Option<[u8; N]> {
    let s = s.trim();
    if s.len() != N * 2 {
        return None;
    }
    let mut out = [0u8; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

/// A big-endian number of up to 8 bytes.
fn be(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0, |value, &b| (value << 8) | u64::from(b))
}

/// A big-endian number of up to 4 bytes, as a size in memory.
fn be_size(bytes: &[u8]) -> usize {
    bytes.iter().fold(0, |value, &b| (value << 8) | usize::from(b))
}

/// A little-endian number of 4 bytes, as a size in memory.
fn le_size(bytes: &[u8], at: usize) -> Result<usize> {
    let value = bytes.get(at..).and_then(|b| b.first_chunk()).ok_or(Error::Format("truncated"))?;
    Ok(u32::from_le_bytes(*value) as usize)
}

/// Reads the active line of `.build.info` (FMT-CASC-001).
fn read_build_info(root: &Path) -> Result<BuildInfo> {
    let text = std::fs::read_to_string(root.join(".build.info"))?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header: Vec<String> = lines
        .next()
        .ok_or(Error::Format(".build.info is empty"))?
        .split('|')
        .map(|c| c.split('!').next().unwrap_or("").to_string())
        .collect();
    let col = |name: &str| header.iter().position(|c| c == name);
    let key_col = col("Build Key").ok_or(Error::Format("no Build Key column"))?;
    let active_col = col("Active");
    let version_col = col("Version");
    let rows: Vec<Vec<&str>> = lines.map(|l| l.split('|').collect()).collect();
    // The active line; if no column says which, the first line.
    let row =
        rows.iter().find(|r| active_col.is_none_or(|c| r.get(c) == Some(&"1"))).ok_or(Error::Format("no active build in .build.info"))?;
    let key = row.get(key_col).ok_or(Error::Format("no build key"))?.to_string();
    let version = version_col.and_then(|c| row.get(c)).unwrap_or(&"").to_string();
    if key.len() != KEY_LEN * 2 || !key.is_ascii() {
        return Err(Error::Format("build key is not 32 hexadecimal digits"));
    }
    Ok(BuildInfo { key, version })
}

/// The path of a configuration file (FMT-CASC-002). `key` is ASCII and at least 4 bytes long.
fn config_path(data_dir: &Path, key: &str) -> PathBuf {
    data_dir.join("config").join(&key[0..2]).join(&key[2..4]).join(key)
}

/// Reads the index files: the highest version of each of the 16 buckets (FMT-CASC-004, 010–014).
fn read_indexes(data_dir: &Path) -> Result<HashMap<IndexKey, Span>> {
    let mut best: [Option<(u32, PathBuf)>; 16] = Default::default();
    for entry in std::fs::read_dir(data_dir.join("data"))? {
        let path = entry?.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.len() != 14 || !name.is_ascii() || path.extension().is_none_or(|e| e != "idx") {
            continue;
        }
        let (Ok(bucket), Ok(version)) = (u8::from_str_radix(&name[0..2], 16), u32::from_str_radix(&name[2..10], 16)) else { continue };
        if let Some(slot) = best.get_mut(bucket as usize)
            && slot.as_ref().is_none_or(|(v, _)| version > *v)
        {
            *slot = Some((version, path));
        }
    }
    let mut index = HashMap::new();
    for (_, path) in best.iter().flatten() {
        parse_index(&std::fs::read(path)?, &mut index)?;
    }
    Ok(index)
}

/// Adds the entries of an index file; the first one of each key stays.
fn parse_index(file: &[u8], index: &mut HashMap<IndexKey, Span>) -> Result<()> {
    let header_size = le_size(file, 0)?;
    let header: &[u8; 8] = file.get(8..).and_then(|b| b.first_chunk()).ok_or(Error::Format("index header"))?;
    let [revision_low, revision_high, _, _, size_bytes, offset_bytes, key_bytes, segment_bits] = *header;
    if u16::from_le_bytes([revision_low, revision_high]) != INDEX_REVISION {
        return Err(Error::Format("index revision is not 7"));
    }
    if usize::from(key_bytes) != INDEX_KEY_LEN {
        return Err(Error::Format("index key length is not 9"));
    }
    if size_bytes > 4 || offset_bytes > 8 || segment_bits > 63 {
        return Err(Error::Format("index field sizes"));
    }
    // The entry block starts at the next 16-byte boundary after the header.
    let start = (8 + header_size).div_ceil(16) * 16;
    let block_size = le_size(file, start)?;
    let entries = file.get(start + 8..start + 8 + block_size).ok_or(Error::Format("index entries"))?;
    let len = INDEX_KEY_LEN + usize::from(offset_bytes) + usize::from(size_bytes);
    for entry in entries.chunks_exact(len) {
        let Some((key, rest)) = entry.split_first_chunk() else { continue };
        let (storage, size) = rest.split_at(usize::from(offset_bytes));
        let storage = be(storage);
        // Measured on 1.23.10: the size field is little-endian.
        let size = size.iter().rev().fold(0, |value, &b| (value << 8) | u32::from(b));
        let archive = u32::try_from(storage >> segment_bits).map_err(|_| Error::Format("index archive number"))?;
        index.entry(*key).or_insert(Span { archive, offset: storage & ((1 << segment_bits) - 1), size });
    }
    Ok(())
}

/// Decodes BLTE data (FMT-CASC-041–043).
fn decode_blte(b: &[u8]) -> Result<Vec<u8>> {
    if b.get(0..4) != Some(b"BLTE") {
        return Err(Error::Format("missing BLTE signature"));
    }
    let header_size = be_size(b.get(4..8).ok_or(Error::Format("BLTE header"))?);
    // Encoded size of each frame.
    let frames: Vec<usize> = if header_size == 0 {
        vec![b.len() - 8]
    } else {
        if b.get(8) != Some(&0x0F) {
            return Err(Error::Format("BLTE frame table flag"));
        }
        let count = be_size(b.get(9..12).ok_or(Error::Format("BLTE count"))?);
        (0..count)
            .map(|i| b.get(12 + i * 24..12 + i * 24 + 4).map(be_size).ok_or(Error::Format("BLTE frame entry")))
            .collect::<Result<_>>()?
    };
    let mut pos = if header_size == 0 { 8 } else { header_size };
    let mut out = Vec::new();
    for size in frames {
        let f = b.get(pos..pos + size).ok_or(Error::Format("BLTE frame data"))?;
        pos += size;
        match f.first() {
            Some(b'N') => out.extend_from_slice(&f[1..]),
            Some(b'Z') => out.extend(miniz_oxide::inflate::decompress_to_vec_zlib(&f[1..]).map_err(|_| Error::Format("zlib frame"))?),
            _ => return Err(Error::Format("unsupported BLTE frame mode")),
        }
    }
    Ok(out)
}

/// Parses ENCODING: which encoded file holds each content (FMT-CASC-020–022).
fn parse_encoding(file: &[u8]) -> Result<HashMap<ContentKey, EncodedFile>> {
    const HEADER: usize = 22;
    const PAGE_SUMMARY: usize = 2 * KEY_LEN;
    let header: &[u8; HEADER] = file.first_chunk().ok_or(Error::Format("ENCODING header"))?;
    if !header.starts_with(b"EN") {
        return Err(Error::Format("ENCODING magic"));
    }
    if usize::from(header[3]) != KEY_LEN || usize::from(header[4]) != KEY_LEN {
        return Err(Error::Format("ENCODING key length"));
    }
    let page_size = be_size(&header[5..7]) * 1024;
    let page_count = be_size(&header[9..13]);
    let strings_size = be_size(&header[18..22]);
    let pages = HEADER + strings_size + page_count * PAGE_SUMMARY;
    let mut map = HashMap::new();
    for i in 0..page_count {
        let start = pages + i * page_size;
        let mut page = file.get(start..start + page_size).ok_or(Error::Format("ENCODING page"))?;
        // Each entry: number of encoded keys, size of the content (5 bytes), content key, encoded keys.
        while let Some((&[count, ref size @ ..], rest)) = page.split_first_chunk::<6>() {
            let Some((content, rest)) = rest.split_first_chunk::<KEY_LEN>() else { break };
            if count == 0 {
                break;
            }
            let encoded = rest.first_chunk::<KEY_LEN>().ok_or(Error::Format("ENCODING entry"))?;
            map.insert(*content, EncodedFile { key: *encoded, size: be(size) });
            page = rest.get(usize::from(count) * KEY_LEN..).unwrap_or_default();
        }
    }
    Ok(map)
}

impl Storage {
    /// Opens the storage of the installation at `root` (the folder that holds `.build.info`).
    ///
    /// # Errors
    ///
    /// [`Error::Io`] if a file cannot be read and [`Error::Format`] if one is damaged or of an unknown version.
    pub fn open(root: &Path) -> Result<Storage> {
        let BuildInfo { key: build_key, version } = read_build_info(root)?;
        let data_dir = root.join("Data");
        let config = std::fs::read_to_string(config_path(&data_dir, &build_key))?;
        let value = |name: &str| -> Option<Vec<String>> {
            config.lines().find_map(|l| {
                let (k, v) = l.split_once('=')?;
                (k.trim() == name).then(|| v.split_whitespace().map(str::to_string).collect())
            })
        };
        let root_key: ContentKey = value("root").and_then(|v| hex_to_bytes(v.first()?)).ok_or(Error::Format("build config: root"))?;
        // Two keys: the one of the content and the one of the encoded file.
        let encoding = value("encoding").ok_or(Error::Format("build config: encoding"))?;
        let encoding_key = |i: usize| encoding.get(i).and_then(|k| hex_to_bytes(k)).ok_or(Error::Format("build config: encoding"));
        let (content_key, encoded_key): (ContentKey, EncodedKey) = (encoding_key(0)?, encoding_key(1)?);

        let mut storage = Storage {
            data_dir,
            build_key,
            version,
            index: read_indexes(&root.join("Data"))?,
            encoding: HashMap::new(),
            root: HashMap::new(),
        };
        let encoding = storage.read_encoded(&encoded_key)?;
        if md5::digest(&encoding) != content_key {
            return Err(Error::Format("ENCODING does not match its content key"));
        }
        storage.encoding = parse_encoding(&encoding)?;
        let root_data = storage.read_content(&root_key)?;
        // StarCraft's ROOT: one `path|ckey[|...]` per line (FMT-CASC-030).
        for line in String::from_utf8_lossy(&root_data).lines() {
            let mut columns = line.split('|');
            if let (Some(path), Some(Some(key))) = (columns.next(), columns.next().map(hex_to_bytes::<KEY_LEN>)) {
                storage.root.insert(path.to_ascii_lowercase().replace('\\', "/"), key);
            }
        }
        Ok(storage)
    }

    /// Reads the encoded file with this encoded key.
    fn read_encoded(&self, key: &EncodedKey) -> Result<Vec<u8>> {
        let span = key
            .first_chunk::<INDEX_KEY_LEN>()
            .and_then(|key| self.index.get(key))
            .ok_or(Error::Format("encoded key missing from the indexes"))?;
        let mut file = File::open(self.data_dir.join("data").join(format!("data.{:03}", span.archive)))?;
        file.seek(SeekFrom::Start(span.offset))?;
        let mut buf = vec![0u8; span.size as usize];
        file.read_exact(&mut buf)?;
        decode_blte(buf.get(DATA_ENTRY_HEADER..).ok_or(Error::Format("data entry header"))?)
    }

    /// Reads a file by its content key, checking its MD5 and size.
    ///
    /// # Errors
    ///
    /// [`Error::Format`] if the storage does not have it or it is damaged, and [`Error::Io`] if it cannot be read.
    pub fn read_content(&self, key: &ContentKey) -> Result<Vec<u8>> {
        let file = self.encoding.get(key).ok_or(Error::Format("content key missing from ENCODING"))?;
        let data = self.read_encoded(&file.key)?;
        if data.len() as u64 != file.size || md5::digest(&data) != *key {
            return Err(Error::Format("file does not match its content key"));
        }
        Ok(data)
    }

    /// Reads a file by its path in ROOT (case-insensitive, `/` or `\`).
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`] if no file has this path, and the errors of [`Storage::read_content`].
    pub fn read(&self, path: &str) -> Result<Vec<u8>> {
        let key = path.to_ascii_lowercase().replace('\\', "/");
        let content = self.root.get(&key).ok_or_else(|| Error::NotFound(path.to_string()))?;
        self.read_content(content)
    }

    /// Every path listed in ROOT, lower case, with `/`.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.root.keys().map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_a_plain_frame() {
        assert_eq!(decode_blte(b"BLTE\0\0\0\0Nhello").unwrap(), b"hello");
    }

    #[test]
    fn damaged_files_are_errors_not_panics() {
        for file in [&b""[..], b"BLTE", b"BLTE\0\0\0\x24\x0F\0\0\x09", b"EN\x01\x10\x10", &[0xFF; 40]] {
            assert!(decode_blte(file).is_err());
            assert!(parse_encoding(file).is_err());
            assert!(parse_index(file, &mut HashMap::new()).is_err());
        }
    }
}
