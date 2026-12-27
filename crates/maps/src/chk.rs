//! Walking the sections of a `CHK` (docs/engine/formats/chk.md).

/// A section: its name and its data.
pub(crate) struct Section<'a> {
    pub name: &'a [u8; 4],
    pub data: &'a [u8],
}

/// The sections of a `CHK`, in the order of the file (FMT-CHK-001). One that runs past the end is cut there
/// (FMT-CHK-002), and one of negative length is left out.
pub(crate) fn sections(chk: &[u8]) -> impl Iterator<Item = Section<'_>> {
    let mut rest = chk;
    std::iter::from_fn(move || {
        loop {
            let (name, after) = rest.split_first_chunk::<4>()?;
            let (length, after) = after.split_first_chunk::<4>()?;
            rest = after;
            let Ok(length) = usize::try_from(i32::from_le_bytes(*length)) else { continue };
            let (data, after) = rest.split_at(length.min(rest.len()));
            rest = after;
            return Some(Section { name, data });
        }
    })
}
