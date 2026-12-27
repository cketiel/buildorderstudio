//! Chunk decompression.
//!
//! Each algorithm sits behind its own function so the backing crate can be
//! replaced without touching the rest of the reader.

use crate::{Codec, Error, Result};

/// Decompresses a zlib chunk (StarCraft: Remastered, 1.18 and later).
///
/// # Errors
///
/// [`Error::Decompress`] if the data is damaged.
pub fn decompress_zlib(input: &[u8]) -> Result<Vec<u8>> {
    miniz_oxide::inflate::decompress_to_vec_zlib(input).map_err(|_| Error::Decompress(Codec::Zlib))
}

/// Decompresses a PKWARE DCL implode chunk (replays older than 1.18).
///
/// # Errors
///
/// [`Error::Decompress`] if the data is damaged.
pub fn decompress_dcl(input: &[u8]) -> Result<Vec<u8>> {
    explode::explode(input).map_err(|_| Error::Decompress(Codec::Dcl))
}
