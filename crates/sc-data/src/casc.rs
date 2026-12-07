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

/// Content key: the MD5 of a file's content.
pub type CKey = [u8; 16];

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
    index: HashMap<[u8; 9], Span>,
    encoding: HashMap<CKey, (CKey, u64)>,
    root: HashMap<String, CKey>,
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

fn be(b: &[u8]) -> u64 {
    b.iter().fold(0u64, |a, &x| (a << 8) | x as u64)
}

fn le32(b: &[u8], at: usize) -> Result<u32> {
    let s = b.get(at..at + 4).ok_or(Error::Format("truncated"))?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// The active line of `.build.info` (FMT-CASC-001): `(build key, version)`.
fn read_build_info(root: &Path) -> Result<(String, String)> {
    let text = std::fs::read_to_string(root.join(".build.info"))?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header: Vec<String> = lines
        .next()
        .ok_or(Error::Format(".build.info is empty"))?
        .split('|')
        .map(|c| c.split('!').next().unwrap_or("").to_string())
        .collect();
    let col = |name: &str| header.iter().position(|c| c == name);
    let (key_col, active_col) = (col("Build Key").ok_or(Error::Format("no Build Key column"))?, col("Active"));
    let version_col = col("Version");
    let rows: Vec<Vec<&str>> = lines.map(|l| l.split('|').collect()).collect();
    // The active line; if no column says which, the first line.
    let row =
        rows.iter().find(|r| active_col.is_none_or(|c| r.get(c) == Some(&"1"))).ok_or(Error::Format("no active build in .build.info"))?;
    let key = row.get(key_col).ok_or(Error::Format("no build key"))?.to_string();
    let version = version_col.and_then(|c| row.get(c)).unwrap_or(&"").to_string();
    Ok((key, version))
}

/// The path of a configuration file (FMT-CASC-002).
fn config_path(data_dir: &Path, key: &str) -> PathBuf {
    data_dir.join("config").join(&key[0..2]).join(&key[2..4]).join(key)
}

/// Reads the index files: the highest version of each of the 16 buckets (FMT-CASC-004, 010–014).
fn read_indexes(data_dir: &Path) -> Result<HashMap<[u8; 9], Span>> {
    let mut best: [Option<(u32, PathBuf)>; 16] = Default::default();
    for entry in std::fs::read_dir(data_dir.join("data"))? {
        let path = entry?.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.len() != 14 || !name.ends_with(".idx") {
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
        let d = std::fs::read(path)?;
        let header_size = le32(&d, 0)? as usize;
        let h = d.get(8..8 + header_size).ok_or(Error::Format("index header"))?;
        if u16::from_le_bytes([h[0], h[1]]) != 7 {
            return Err(Error::Format("index revision is not 7"));
        }
        let (size_bytes, offset_bytes, key_bytes, segment_bits) = (h[4] as usize, h[5] as usize, h[6] as usize, h[7] as u32);
        if key_bytes != 9 {
            return Err(Error::Format("index key length is not 9"));
        }
        // The entry block starts at the next 16-byte boundary after the header.
        let start = (8 + header_size).div_ceil(16) * 16;
        let block_size = le32(&d, start)? as usize;
        let entries = d.get(start + 8..start + 8 + block_size).ok_or(Error::Format("index entries"))?;
        let len = key_bytes + offset_bytes + size_bytes;
        for e in entries.chunks_exact(len) {
            let key: [u8; 9] = e[..9].try_into().unwrap();
            let storage = be(&e[9..9 + offset_bytes]);
            // Measured on 1.23.10: the size field is little-endian.
            let size = e[9 + offset_bytes..len].iter().rev().fold(0u32, |a, &x| (a << 8) | x as u32);
            let span = Span { archive: (storage >> segment_bits) as u32, offset: storage & ((1u64 << segment_bits) - 1), size };
            index.entry(key).or_insert(span);
        }
    }
    Ok(index)
}

/// Decodes BLTE data (FMT-CASC-041–043).
fn decode_blte(b: &[u8]) -> Result<Vec<u8>> {
    if b.get(0..4) != Some(b"BLTE") {
        return Err(Error::Format("missing BLTE signature"));
    }
    let header_size = be(b.get(4..8).ok_or(Error::Format("BLTE header"))?) as usize;
    let frames: Vec<(usize, usize)> = if header_size == 0 {
        vec![(b.len() - 8, 0)]
    } else {
        if b.get(8) != Some(&0x0F) {
            return Err(Error::Format("BLTE frame table flag"));
        }
        let count = be(b.get(9..12).ok_or(Error::Format("BLTE count"))?) as usize;
        (0..count)
            .map(|i| {
                let e = b.get(12 + i * 24..12 + i * 24 + 8).ok_or(Error::Format("BLTE frame entry"))?;
                Ok((be(&e[0..4]) as usize, be(&e[4..8]) as usize))
            })
            .collect::<Result<_>>()?
    };
    let mut pos = if header_size == 0 { 8 } else { header_size };
    let mut out = Vec::new();
    for (enc, _content) in frames {
        let f = b.get(pos..pos + enc).ok_or(Error::Format("BLTE frame data"))?;
        pos += enc;
        match f.first() {
            Some(b'N') => out.extend_from_slice(&f[1..]),
            Some(b'Z') => out.extend(miniz_oxide::inflate::decompress_to_vec_zlib(&f[1..]).map_err(|_| Error::Format("zlib frame"))?),
            _ => return Err(Error::Format("unsupported BLTE frame mode")),
        }
    }
    Ok(out)
}

/// Parses ENCODING: content key → (encoded key, content size) (FMT-CASC-020–022).
fn parse_encoding(d: &[u8]) -> Result<HashMap<CKey, (CKey, u64)>> {
    if d.get(0..2) != Some(b"EN") {
        return Err(Error::Format("ENCODING magic"));
    }
    let (ckey_len, ekey_len) = (d[3] as usize, d[4] as usize);
    if ckey_len != 16 || ekey_len != 16 {
        return Err(Error::Format("ENCODING key length"));
    }
    let page_size = be(&d[5..7]) as usize * 1024;
    let page_count = be(&d[9..13]) as usize;
    let espec = be(&d[18..22]) as usize;
    let table = 22 + espec;
    let pages = table + page_count * 32;
    let mut map = HashMap::new();
    for p in 0..page_count {
        let page = d.get(pages + p * page_size..pages + (p + 1) * page_size).ok_or(Error::Format("ENCODING page"))?;
        let mut i = 0;
        while i + 6 + 16 <= page.len() {
            let count = page[i] as usize;
            if count == 0 {
                break;
            }
            let size = be(&page[i + 1..i + 6]);
            let ckey: CKey = page[i + 6..i + 22].try_into().unwrap();
            let ekey: CKey = page.get(i + 22..i + 38).ok_or(Error::Format("ENCODING entry"))?.try_into().unwrap();
            map.insert(ckey, (ekey, size));
            i += 6 + 16 + count * 16;
        }
    }
    Ok(map)
}

impl Storage {
    /// Opens the storage of the installation at `root` (the folder that holds `.build.info`).
    pub fn open(root: &Path) -> Result<Storage> {
        let (build_key, version) = read_build_info(root)?;
        let data_dir = root.join("Data");
        let config = std::fs::read_to_string(config_path(&data_dir, &build_key))?;
        let value = |name: &str| -> Option<Vec<String>> {
            config.lines().find_map(|l| {
                let (k, v) = l.split_once('=')?;
                (k.trim() == name).then(|| v.split_whitespace().map(str::to_string).collect())
            })
        };
        let root_ckey: CKey = value("root").and_then(|v| hex_to_bytes(v.first()?)).ok_or(Error::Format("build config: root"))?;
        let enc = value("encoding").ok_or(Error::Format("build config: encoding"))?;
        let enc_ckey: CKey = hex_to_bytes(enc.first().ok_or(Error::Format("encoding ckey"))?).ok_or(Error::Format("encoding ckey"))?;
        let enc_ekey: CKey = hex_to_bytes(enc.get(1).ok_or(Error::Format("encoding ekey"))?).ok_or(Error::Format("encoding ekey"))?;

        let mut s = Storage {
            data_dir,
            build_key,
            version,
            index: read_indexes(&root.join("Data"))?,
            encoding: HashMap::new(),
            root: HashMap::new(),
        };
        let enc_data = s.read_ekey(&enc_ekey)?;
        if md5::digest(&enc_data) != enc_ckey {
            return Err(Error::Format("ENCODING does not match its content key"));
        }
        s.encoding = parse_encoding(&enc_data)?;
        let root_data = s.read_ckey(&root_ckey)?;
        // StarCraft's ROOT: one `path|ckey[|...]` per line (FMT-CASC-030).
        for line in String::from_utf8_lossy(&root_data).lines() {
            let mut cols = line.split('|');
            if let (Some(path), Some(Some(ckey))) = (cols.next(), cols.next().map(hex_to_bytes::<16>)) {
                s.root.insert(path.to_ascii_lowercase().replace('\\', "/"), ckey);
            }
        }
        Ok(s)
    }

    /// Reads the encoded file whose encoded key is `ekey`.
    fn read_ekey(&self, ekey: &CKey) -> Result<Vec<u8>> {
        let key: [u8; 9] = ekey[..9].try_into().unwrap();
        let span = self.index.get(&key).ok_or(Error::Format("encoded key missing from the indexes"))?;
        let mut f = File::open(self.data_dir.join("data").join(format!("data.{:03}", span.archive)))?;
        f.seek(SeekFrom::Start(span.offset))?;
        let mut buf = vec![0u8; span.size as usize];
        f.read_exact(&mut buf)?;
        // A 30-byte header precedes the BLTE data (FMT-CASC-040).
        decode_blte(buf.get(30..).ok_or(Error::Format("data entry header"))?)
    }

    /// Reads a file by its content key, checking its MD5 and size.
    pub fn read_ckey(&self, ckey: &CKey) -> Result<Vec<u8>> {
        let (ekey, size) = self.encoding.get(ckey).ok_or(Error::Format("content key missing from ENCODING"))?;
        let data = self.read_ekey(ekey)?;
        if data.len() as u64 != *size || md5::digest(&data) != *ckey {
            return Err(Error::Format("file does not match its content key"));
        }
        Ok(data)
    }

    /// Reads a file by its path in ROOT (case-insensitive, `/` or `\`).
    pub fn read(&self, path: &str) -> Result<Vec<u8>> {
        let key = path.to_ascii_lowercase().replace('\\', "/");
        let ckey = self.root.get(&key).ok_or_else(|| Error::NotFound(path.to_string()))?;
        self.read_ckey(ckey)
    }

    /// Every path listed in ROOT, lower case, with `/`.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.root.keys().map(String::as_str)
    }
}
