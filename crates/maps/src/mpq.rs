//! Taking one file out of an MPQ archive, which is what a map file is (docs/engine/formats/mpq.md).
//!
//! Protected maps bend the format: tables that run past the end, sizes that are not true, entries that lead
//! nowhere. What can still be read is read, and nothing is trusted.

use crate::map_file::Error;

/// Signature of the header, and the steps it is looked for at.
const SIGNATURE: &[u8; 4] = b"MPQ\x1a";
const HEADER_STEP: usize = 512;
const HEADER_SIZE: usize = 32;
/// Bytes of an entry of the hash table and of the block table.
const ENTRY: usize = 16;
/// Most entries a table of a map may have. A map with thousands of sounds has more than a hundred thousand.
const MAX_ENTRIES: usize = 1 << 20;
/// The largest a file of a map may be once unpacked. The largest one seen takes 39 MB.
const MAX_FILE: usize = 128 << 20;
/// Bytes of the smallest sector, and the largest number of times it is doubled.
const SMALLEST_SECTOR: usize = 512;
const MAX_SHIFT: u16 = 12;

/// Block index of an entry never used, which ends a search, and of one deleted (FMT-MPQ-021).
const FREE: u32 = 0xFFFF_FFFF;
const DELETED: u32 = 0xFFFF_FFFE;
/// Bits of a block index that count.
const INDEX_BITS: u32 = 0x0FFF_FFFF;

/// Flags of a file (docs/engine/formats/mpq.md, block table).
const IMPLODED: u32 = 0x0000_0100;
const COMPRESSED: u32 = 0x0000_0200;
const ENCRYPTED: u32 = 0x0001_0000;
const ADJUSTED_KEY: u32 = 0x0002_0000;
const SINGLE_UNIT: u32 = 0x0100_0000;

/// Methods of a compressed sector, in its first byte (FMT-MPQ-051).
const ZLIB: u8 = 0x02;
const PKWARE: u8 = 0x08;

/// What a hash is for (FMT-MPQ-022, FMT-MPQ-023).
#[derive(Clone, Copy)]
enum HashKind {
    Slot = 0x000,
    NameA = 0x100,
    NameB = 0x200,
    Key = 0x300,
}

/// The numbers names are hashed and data encrypted with (FMT-MPQ-040).
struct Cipher(Vec<u32>);

impl Cipher {
    fn new() -> Cipher {
        let mut table = vec![0; 0x500];
        let mut seed: u32 = 0x0010_0001;
        let mut next = || {
            seed = (seed * 125 + 3) % 0x002A_AAAB;
            seed & 0xFFFF
        };
        for i in 0..0x100 {
            for part in 0..5 {
                table[part * 0x100 + i] = next() << 16 | next();
            }
        }
        Cipher(table)
    }

    /// FMT-MPQ-041.
    fn hash(&self, name: &str, kind: HashKind) -> u32 {
        let (mut a, mut b) = (0x7FED_7FED_u32, 0xEEEE_EEEE_u32);
        for c in name.bytes().map(|c| c.to_ascii_uppercase()) {
            a = self.0[kind as usize + usize::from(c)] ^ a.wrapping_add(b);
            b = u32::from(c).wrapping_add(a).wrapping_add(b).wrapping_add(b << 5).wrapping_add(3);
        }
        a
    }

    /// Decrypts whole `u32` values; the bytes left over stay as they are (FMT-MPQ-042).
    fn decrypt(&self, data: &mut [u8], mut key: u32) {
        let mut sum = 0xEEEE_EEEE_u32;
        for word in data.as_chunks_mut::<4>().0 {
            sum = sum.wrapping_add(self.0[0x400 + (key & 0xFF) as usize]);
            let value = u32::from_le_bytes(*word) ^ key.wrapping_add(sum);
            key = (!key << 21).wrapping_add(0x1111_1111) | key >> 11;
            sum = value.wrapping_add(sum).wrapping_add(sum << 5).wrapping_add(3);
            *word = value.to_le_bytes();
        }
    }
}

/// A `u32` at a place of some bytes; 0 past their end.
fn u32_at(data: &[u8], at: usize) -> u32 {
    data.get(at..).and_then(|d| d.first_chunk::<4>()).map_or(0, |d| u32::from_le_bytes(*d))
}

fn size_at(data: &[u8], at: usize) -> usize {
    usize::try_from(u32_at(data, at)).unwrap_or(usize::MAX)
}

/// An archive with its tables decrypted.
struct Archive<'a> {
    cipher: Cipher,
    /// From the header on, and the whole file: offsets count from the first and may go round to the second.
    base: usize,
    data: &'a [u8],
    sector: usize,
    hashes: Vec<u8>,
    blocks: Vec<u8>,
}

/// Reads a file of an archive.
///
/// # Errors
///
/// [`Error`] when these bytes are not an archive, when the file is not there or when it cannot be unpacked.
pub(crate) fn read(data: &[u8], name: &str) -> Result<Vec<u8>, Error> {
    Archive::open(data)?.file(name)
}

impl<'a> Archive<'a> {
    fn open(data: &'a [u8]) -> Result<Archive<'a>, Error> {
        let is_header = |&at: &usize| data[at..].starts_with(SIGNATURE) && data.len() - at >= HEADER_SIZE;
        let base = (0..data.len()).step_by(HEADER_STEP).find(is_header).ok_or(Error::NotAMap)?;
        let header = &data[base..];
        let shift = u16::from_le_bytes([header[14], header[15]]).min(MAX_SHIFT);
        let cipher = Cipher::new();
        let table = |offset: usize, count: usize, name: &str| {
            let count = count & INDEX_BITS as usize;
            let start = offset_in(base, u32_at(header, offset)).min(data.len());
            let end = start.saturating_add(count.min(MAX_ENTRIES) * ENTRY).min(data.len());
            let mut table = data[start..end].to_vec();
            cipher.decrypt(&mut table, cipher.hash(name, HashKind::Key));
            table
        };
        let hashes = table(16, size_at(header, 24), "(hash table)");
        let blocks = table(20, size_at(header, 28), "(block table)");
        Ok(Archive { cipher, base, data, sector: SMALLEST_SECTOR << shift, hashes, blocks })
    }

    /// The file of a name. A name can be more than once, some of them false: the first that reads is taken.
    fn file(&self, name: &str) -> Result<Vec<u8>, Error> {
        // The table may be cut short, but its size is still the one names were placed with.
        let count = (size_at(&self.data[self.base..], 24) & INDEX_BITS as usize).min(MAX_ENTRIES);
        if count == 0 {
            return Err(Error::Damaged);
        }
        let (a, b) = (self.cipher.hash(name, HashKind::NameA), self.cipher.hash(name, HashKind::NameB));
        // It should be a power of two, but there are maps with 1000 entries.
        let first = self.cipher.hash(name, HashKind::Slot) as usize & (count - 1);
        let mut result = Err(Error::NotAMap);
        for i in 0..count {
            let at = ((first + i) % count) * ENTRY;
            let Some(entry) = self.hashes.get(at..at + ENTRY) else { continue };
            let block = u32_at(entry, 12);
            if block == FREE {
                break;
            }
            if block == DELETED || (u32_at(entry, 0), u32_at(entry, 4)) != (a, b) {
                continue;
            }
            let at = (block & INDEX_BITS) as usize * ENTRY;
            result = self.blocks.get(at..at + ENTRY).ok_or(Error::Damaged).and_then(|block| self.unpack(block, name));
            if result.is_ok() {
                break;
            }
        }
        result
    }

    /// Unpacks the file of an entry of the block table.
    fn unpack(&self, block: &[u8], name: &str) -> Result<Vec<u8>, Error> {
        let (offset, stored, size, flags) = (u32_at(block, 0), size_at(block, 4), size_at(block, 8), u32_at(block, 12));
        let data = self.data.get(offset_in(self.base, offset)..).ok_or(Error::Damaged)?;
        if size > MAX_FILE {
            return Err(Error::Damaged);
        }
        let mut key = self.cipher.hash(name.rsplit('\\').next().unwrap_or(name), HashKind::Key);
        if flags & ADJUSTED_KEY != 0 {
            key = key.wrapping_add(offset) ^ u32_at(block, 8);
        }
        if flags & SINGLE_UNIT != 0 {
            return self.sector(&data[..stored.min(data.len())], key, size, flags);
        }
        let is_packed = flags & (IMPLODED | COMPRESSED) != 0;
        let count = size.div_ceil(self.sector);
        let mut ends = Vec::new();
        if is_packed {
            // The table with where each sector starts, and the last one ends (FMT-MPQ-050).
            ends = data.get(..(count + 1) * 4).ok_or(Error::Damaged)?.to_vec();
            if flags & ENCRYPTED != 0 {
                self.cipher.decrypt(&mut ends, key.wrapping_sub(1));
            }
        }
        let mut out = Vec::with_capacity(size);
        for i in 0..count {
            let want = self.sector.min(size - i * self.sector);
            let range = if is_packed { size_at(&ends, i * 4)..size_at(&ends, i * 4 + 4) } else { i * self.sector..i * self.sector + want };
            out.extend(self.sector(data.get(range).ok_or(Error::Damaged)?, key, want, flags)?);
            key = key.wrapping_add(1);
        }
        Ok(out)
    }

    /// Unpacks a sector that takes `want` bytes. One that did not get smaller is kept as it was.
    fn sector(&self, packed: &[u8], key: u32, want: usize, flags: u32) -> Result<Vec<u8>, Error> {
        let mut data = packed.to_vec();
        if flags & ENCRYPTED != 0 {
            self.cipher.decrypt(&mut data, key);
        }
        if data.len() < want {
            data = if flags & IMPLODED != 0 {
                explode(&data)?
            } else if flags & COMPRESSED != 0 {
                match data.split_first() {
                    Some((&PKWARE, rest)) => explode(rest)?,
                    Some((&ZLIB, rest)) => {
                        miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(rest, want).map_err(|_| Error::Damaged)?
                    }
                    Some((&method, _)) => return Err(Error::UnknownCompression(method)),
                    None => return Err(Error::Damaged),
                }
            } else {
                return Err(Error::Damaged);
            };
        }
        data.truncate(want);
        Ok(data)
    }
}

/// Where an offset of the archive is in the whole file. Protected maps have some that go round.
fn offset_in(base: usize, offset: u32) -> usize {
    let base = u32::try_from(base).unwrap_or(u32::MAX);
    usize::try_from(base.wrapping_add(offset)).unwrap_or(usize::MAX)
}

fn explode(data: &[u8]) -> Result<Vec<u8>, Error> {
    replay::decompress::decompress_dcl(data).map_err(|_| Error::Damaged)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// An archive with one file, as the map editor makes them: in sectors, packed with zlib and encrypted.
    pub(crate) fn archive(name: &str, content: &[u8], flags: u32) -> Vec<u8> {
        let cipher = Cipher::new();
        let encrypt = |data: &mut [u8], mut key: u32| {
            let mut sum = 0xEEEE_EEEE_u32;
            for word in data.as_chunks_mut::<4>().0 {
                sum = sum.wrapping_add(cipher.0[0x400 + (key & 0xFF) as usize]);
                let value = u32::from_le_bytes(*word);
                *word = (value ^ key.wrapping_add(sum)).to_le_bytes();
                key = (!key << 21).wrapping_add(0x1111_1111) | key >> 11;
                sum = value.wrapping_add(sum).wrapping_add(sum << 5).wrapping_add(3);
            }
        };
        let size = u32::try_from(content.len()).unwrap();
        let offset = u32::try_from(HEADER_SIZE).unwrap();
        let mut key = cipher.hash(name.rsplit('\\').next().unwrap(), HashKind::Key);
        if flags & ADJUSTED_KEY != 0 {
            key = key.wrapping_add(offset) ^ size;
        }
        let mut body = Vec::new();
        let sectors: Vec<Vec<u8>> = content
            .chunks(SMALLEST_SECTOR)
            .map(|chunk| {
                let packed = [vec![ZLIB], miniz_oxide::deflate::compress_to_vec_zlib(chunk, 6)].concat();
                if flags & COMPRESSED != 0 && packed.len() < chunk.len() { packed } else { chunk.to_vec() }
            })
            .collect();
        if flags & COMPRESSED != 0 {
            let mut at = u32::try_from((sectors.len() + 1) * 4).unwrap();
            let mut ends = at.to_le_bytes().to_vec();
            for sector in &sectors {
                at += u32::try_from(sector.len()).unwrap();
                ends.extend(at.to_le_bytes());
            }
            if flags & ENCRYPTED != 0 {
                encrypt(&mut ends, key.wrapping_sub(1));
            }
            body.extend(ends);
        }
        for (i, mut sector) in sectors.into_iter().enumerate() {
            if flags & ENCRYPTED != 0 {
                encrypt(&mut sector, key.wrapping_add(u32::try_from(i).unwrap()));
            }
            body.extend(sector);
        }
        let entry = |values: [u32; 4]| values.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
        let mut hashes = entry([cipher.hash(name, HashKind::NameA), cipher.hash(name, HashKind::NameB), 0, 0]);
        encrypt(&mut hashes, cipher.hash("(hash table)", HashKind::Key));
        let stored = u32::try_from(body.len()).unwrap();
        let mut blocks = entry([offset, stored, size, flags | 0x8000_0000]);
        encrypt(&mut blocks, cipher.hash("(block table)", HashKind::Key));
        let tables = offset + stored;
        let mut out = SIGNATURE.to_vec();
        for value in [offset, tables + 32, 0, tables, tables + 16, 1, 1] {
            out.extend(value.to_le_bytes());
        }
        [out, body, hashes, blocks].concat()
    }

    #[test]
    fn a_file_is_read_however_it_is_kept() {
        let content: Vec<u8> = (0..2000_u32).flat_map(|i| (i / 7).to_le_bytes()).collect();
        for flags in [0, COMPRESSED, ENCRYPTED, COMPRESSED | ENCRYPTED, COMPRESSED | ENCRYPTED | ADJUSTED_KEY] {
            let data = archive("staredit\\scenario.chk", &content, flags);
            assert_eq!(read(&data, "staredit\\scenario.chk").as_ref(), Ok(&content), "{flags:x}");
            assert_eq!(read(&data, "other"), Err(Error::NotAMap));
            // The header can be further on, after something else.
            let moved = [vec![7; HEADER_STEP], data].concat();
            assert_eq!(read(&moved, "staredit\\scenario.chk").as_ref(), Ok(&content), "{flags:x}");
        }
    }

    #[test]
    fn the_keys_of_the_tables_are_those_of_the_format() {
        let cipher = Cipher::new();
        assert_eq!(cipher.hash("(hash table)", HashKind::Key), 0xC3AF_3770);
        assert_eq!(cipher.hash("(block table)", HashKind::Key), 0xEC83_B3A3);
    }

    #[test]
    fn a_damaged_archive_is_an_error_and_never_a_panic() {
        let content = vec![5; 3000];
        let data = archive("a", &content, COMPRESSED | ENCRYPTED);
        for end in 0..data.len() {
            assert!(read(&data[..end], "a").is_err(), "{end}");
        }
        for at in 0..data.len() {
            let mut data = data.clone();
            data[at] ^= 0x5A;
            let _ = read(&data, "a");
        }
    }
}
