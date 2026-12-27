//! An image in memory, and how to write it as a PNG.

use std::io;

/// Bytes of a pixel: red, green, blue and alpha.
pub(crate) const PIXEL: usize = 4;

/// An RGBA image, row by row.
#[derive(Debug, Clone)]
pub(crate) struct Image {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) pixels: Vec<u8>,
}

impl Image {
    /// A transparent image.
    pub(crate) fn new(width: usize, height: usize) -> Self {
        Image { width, height, pixels: vec![0; width * height * PIXEL] }
    }

    pub(crate) fn pixel(&self, x: usize, y: usize) -> [u8; PIXEL] {
        let at = self.offset(x, y);
        std::array::from_fn(|i| self.pixels[at + i])
    }

    pub(crate) fn set_pixel(&mut self, x: usize, y: usize, color: [u8; PIXEL]) {
        let at = self.offset(x, y);
        self.pixels[at..at + PIXEL].copy_from_slice(&color);
    }

    fn offset(&self, x: usize, y: usize) -> usize {
        (y * self.width + x) * PIXEL
    }

    /// The image as a PNG file.
    pub(crate) fn to_png(&self) -> io::Result<Vec<u8>> {
        let mut rows = Vec::with_capacity(self.pixels.len() + self.height);
        for row in self.pixels.chunks_exact(self.width * PIXEL) {
            // Row without a filter.
            rows.push(0);
            rows.extend_from_slice(row);
        }
        let mut header = Vec::new();
        header.extend_from_slice(&png_size(self.width)?);
        header.extend_from_slice(&png_size(self.height)?);
        // Eight bits per channel, RGBA, and the only compression, filter and order without interlacing.
        header.extend_from_slice(&[8, 6, 0, 0, 0]);
        let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
        write_chunk(&mut file, *b"IHDR", &header)?;
        write_chunk(&mut file, *b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(&rows, 6))?;
        write_chunk(&mut file, *b"IEND", &[])?;
        Ok(file)
    }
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
