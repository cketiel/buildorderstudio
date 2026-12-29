//! A file with something of many maps, each compressed on its own: only the maps looked at are unpacked.
//!
//! The number of maps (`u16`), then for each its fingerprint (8 bytes) and the length of its data (`u32`), then
//! the data of each, deflated. Numbers are little-endian.

use crate::MapId;

/// The largest a map's data may be once unpacked: far more than any map takes.
const MAX_UNPACKED: usize = 1 << 20;

/// What one map has in a pack, still compressed.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Packed<'a> {
    pub id: MapId,
    data: &'a [u8],
}

impl Packed<'_> {
    /// The data; `None` when it is damaged.
    pub(crate) fn unpack(&self) -> Option<Vec<u8>> {
        miniz_oxide::inflate::decompress_to_vec_with_limit(self.data, MAX_UNPACKED).ok()
    }
}

/// The maps of a pack; `None` when it is cut short.
pub(crate) fn entries(pack: &[u8]) -> Option<Vec<Packed<'_>>> {
    let (count, rest) = pack.split_first_chunk::<2>()?;
    let (index, mut rest) = rest.split_at_checked(usize::from(u16::from_le_bytes(*count)) * 12)?;
    let mut out = Vec::new();
    for entry in index.as_chunks::<12>().0 {
        let [id @ .., a, b, c, d] = *entry;
        let (data, after) = rest.split_at_checked(usize::try_from(u32::from_le_bytes([a, b, c, d])).ok()?)?;
        out.push(Packed { id: MapId::from_bytes(id), data });
        rest = after;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pack_gives_each_map_its_data_and_a_short_one_nothing() {
        let blobs: Vec<Vec<u8>> = [&b"one"[..], b"another"].iter().map(|d| miniz_oxide::deflate::compress_to_vec(d, 6)).collect();
        let mut pack = 2u16.to_le_bytes().to_vec();
        for (i, blob) in blobs.iter().enumerate() {
            pack.extend([u8::try_from(i).unwrap(); 8]);
            pack.extend(u32::try_from(blob.len()).unwrap().to_le_bytes());
        }
        pack.extend(blobs.concat());
        let read = entries(&pack).unwrap();
        assert_eq!(read[0].id, MapId::from_bytes([0; 8]));
        assert_eq!(read[1].unpack().unwrap(), b"another");
        assert!((0..pack.len()).all(|end| entries(&pack[..end]).is_none()));
    }
}
