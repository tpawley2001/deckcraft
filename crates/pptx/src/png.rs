//! Small PNG images the writers generate: the placeholder written when a picture's media is
//! missing (a 1×1 fully transparent RGBA PNG, kept as its fixed bytes), and [`encode`], a minimal
//! uncompressed encoder for tiny generated images such as pattern tiles (signature, IHDR, one
//! IDAT holding a zlib stream of stored deflate blocks, IEND).

/// The PNG file, byte for byte what the former local encoder produced.
const TRANSPARENT_1X1: [u8; 73] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
    0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x10, 0x49, 0x44, 0x41, 0x54, 0x78, 0x01, 0x01, 0x05, 0x00, 0xFA, 0xFF,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05, 0x00, 0x01, 0x64, 0x78, 0x95, 0x38, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60,
    0x82,
];

/// A 1×1 fully transparent RGBA PNG.
pub fn transparent_1x1() -> Vec<u8> {
    TRANSPARENT_1X1.to_vec()
}

/// The layout of the pixels handed to [`encode`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorType {
    /// Three bytes per pixel: red, green, blue.
    Rgb,
    /// Four bytes per pixel: red, green, blue, alpha (straight).
    Rgba,
}

impl ColorType {
    fn channels(self) -> usize {
        match self {
            ColorType::Rgb => 3,
            ColorType::Rgba => 4,
        }
    }
    /// The PNG IHDR colour type code.
    fn code(self) -> u8 {
        match self {
            ColorType::Rgb => 2,
            ColorType::Rgba => 6,
        }
    }
}

/// An 8-bit PNG of `width × height` pixels, rows top to bottom. Returns `None` when `pixels`
/// does not hold exactly `width × height` pixels of `color`, or a size is zero or too large.
/// The image data is stored uncompressed, so this suits small images only.
pub fn encode(width: u32, height: u32, color: ColorType, pixels: &[u8]) -> Option<Vec<u8>> {
    if width == 0 || height == 0 || width > 0x7FFF_FFFF || height > 0x7FFF_FFFF {
        return None;
    }
    let row = (width as usize).checked_mul(color.channels())?;
    if pixels.len() != row.checked_mul(height as usize)? {
        return None;
    }
    // Scanlines, each led by filter type 0 (none).
    let mut raw = Vec::with_capacity((row + 1) * height as usize);
    for line in pixels.chunks(row.max(1)) {
        raw.push(0);
        raw.extend_from_slice(line);
    }
    // zlib stream: header (deflate, 32K window, no preset dictionary, fastest), stored blocks, Adler-32.
    let mut z = vec![0x78, 0x01];
    let mut blocks = raw.chunks(0xFFFF).peekable();
    if blocks.peek().is_none() {
        z.extend_from_slice(&[1, 0, 0, 0xFF, 0xFF]);
    }
    while let Some(block) = blocks.next() {
        let last = blocks.peek().is_none();
        z.push(u8::from(last)); // BFINAL, BTYPE = 00 (stored)
        let len = block.len() as u16;
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(block);
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, color.code(), 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    Some(out)
}

/// Appends one PNG chunk: length, type, data, CRC-32 of type and data.
fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(crc32_update(0xFFFF_FFFF, kind), data);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// Continues a CRC-32 (ISO 3309, reflected polynomial 0xEDB88320) register over `data`.
fn crc32_update(mut crc: u32, data: &[u8]) -> u32 {
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    crc
}

/// Finishes a CRC-32 register after `data`.
fn crc32(crc: u32, data: &[u8]) -> u32 {
    !crc32_update(crc, data)
}

/// The Adler-32 checksum zlib appends to its stream.
fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
        a = (a + u32::from(x)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    #[test]
    fn encoded_rgb_and_rgba_decode_back() {
        use super::{ColorType, encode};
        let (w, h) = (5u32, 3u32);
        let rgb: Vec<u8> = (0..w * h * 3).map(|i| (i * 7) as u8).collect();
        let png = encode(w, h, ColorType::Rgb, &rgb).unwrap();
        let img = image::load_from_memory(&png).unwrap().to_rgb8();
        assert_eq!(img.dimensions(), (w, h));
        assert_eq!(img.into_raw(), rgb);

        let rgba: Vec<u8> = (0..w * h * 4).map(|i| (i * 13 + 1) as u8).collect();
        let png = encode(w, h, ColorType::Rgba, &rgba).unwrap();
        let img = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(img.into_raw(), rgba);

        // A body longer than one stored block (65 535 bytes) still decodes.
        let big = vec![0x5Au8; 200 * 120 * 3];
        let png = encode(200, 120, ColorType::Rgb, &big).unwrap();
        assert_eq!(image::load_from_memory(&png).unwrap().to_rgb8().into_raw(), big);

        assert!(encode(2, 2, ColorType::Rgb, &[0; 11]).is_none());
        assert!(encode(0, 2, ColorType::Rgb, &[]).is_none());
    }

    #[test]
    fn placeholder_is_a_transparent_1x1_png() {
        let png = super::transparent_1x1();
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        // IHDR: 1×1, 8-bit RGBA, no interlace.
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(&png[16..29], &[0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0]);
        assert!(png.ends_with(b"IEND\xAE\x42\x60\x82"));
        // The stored scanline: filter byte 0, then one pixel with zero alpha.
        assert_eq!(&png[49..54], &[0, 0, 0, 0, 0]);
    }
}
