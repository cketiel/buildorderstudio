//! Little-endian numbers of a file.

pub(crate) fn u16_at(file: &[u8], offset: usize) -> Option<u16> {
    file.get(offset..)?.first_chunk().map(|b| u16::from_le_bytes(*b))
}

pub(crate) fn u32_at(file: &[u8], offset: usize) -> Option<u32> {
    file.get(offset..)?.first_chunk().map(|b| u32::from_le_bytes(*b))
}
