//! Writes an image as a PNG.

use std::io;

use sc_data::dds::{Image, PIXEL};

/// The image as a PNG file.
pub(crate) fn to_png(image: &Image) -> io::Result<Vec<u8>> {
    let mut rows = Vec::with_capacity(image.pixels.len() + image.height);
    for row in image.pixels.chunks_exact(image.width * PIXEL) {
        // Row without a filter.
        rows.push(0);
        rows.extend_from_slice(row);
    }
    let mut header = Vec::new();
    header.extend_from_slice(&png_size(image.width)?);
    header.extend_from_slice(&png_size(image.height)?);
    // Eight bits per channel, RGBA, and the only compression, filter and order without interlacing.
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
    write_chunk(&mut file, *b"IHDR", &header)?;
    write_chunk(&mut file, *b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(&rows, 6))?;
    write_chunk(&mut file, *b"IEND", &[])?;
    Ok(file)
}

/// A size as PNG stores it.
fn png_size(size: usize) -> io::Result<[u8; 4]> {
    u32::try_from(size).map(u32::to_be_bytes).map_err(io::Error::other)
}

fn write_chunk(file: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) -> io::Result<()> {
    file.extend_from_slice(&png_size(data.len())?);
    let start = file.len();
    file.extend_from_slice(&kind);
    file.extend_from_slice(data);
    let checksum = crc32(&file[start..]);
    file.extend_from_slice(&checksum.to_be_bytes());
    Ok(())
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { 0xedb8_8320 ^ (crc >> 1) } else { crc >> 1 };
        }
    }
    !crc
}
