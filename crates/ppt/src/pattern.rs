//! Pattern fills (`fillType` 1, [MS-ODRAW] 2.4.15 MSOFILLTYPE): the `fillBlip` is an 8 × 8,
//! one-bit-per-pixel DIB (an OfficeArtBlipDIB, 2.2.47) whose palette index 0 pixels take
//! `fillColor` and index 1 pixels `fillBackColor`. They import as the DrawingML preset pattern
//! ([ECMA-376] 20.1.10.51) with the same cell, or the nearest percentage preset. A two-colour
//! bitmap of another size is tiled as a picture recoloured in the two fill colours.

use crate::record::Rec;
use deckcraft_model::pattern::PRESET_TILES;

/// A two-colour pattern bitmap of any size: `fg` holds one entry per pixel, rows from the top,
/// `true` for a palette index 0 pixel (one that takes `fillColor`).
#[derive(Clone, Debug, PartialEq)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub fg: Vec<bool>,
}

/// Largest pattern bitmap decoded, in pixels; bounds the work on a hostile header.
const MAX_PIXELS: u64 = 1 << 20;

impl Bitmap {
    /// The 8 × 8 cell (see [`mask`]) when the bitmap is 8 × 8.
    pub fn mask(&self) -> Option<[u8; 8]> {
        if self.width != 8 || self.height != 8 {
            return None;
        }
        let mut out = [0u8; 8];
        for (y, slot) in out.iter_mut().enumerate() {
            for x in 0..8 {
                if *self.fg.get(y.checked_mul(8)?.checked_add(x)?)? {
                    *slot |= 0x80 >> x;
                }
            }
        }
        Some(out)
    }
}

/// The pattern cell of a blip: byte `y` is row `y` from the top, bit 7 the leftmost pixel, a set
/// bit a pixel that takes `fillColor`. `None` unless it is an 8 × 8, 1-bpp, uncompressed DIB.
pub fn mask(blip: &Rec) -> Option<[u8; 8]> {
    bitmap(blip).filter(|b| b.bits == 1).and_then(|b| b.bitmap.mask())
}

/// The pattern bitmap of a blip, of any size: an uncompressed DIB (OfficeArtBlipDIB) of 1, 4 or
/// 8 bits per pixel whose pixels use only palette indexes 0 and 1. `None` for anything else.
pub fn two_colour(blip: &Rec) -> Option<Bitmap> {
    bitmap(blip).map(|b| b.bitmap)
}

struct Decoded {
    bitmap: Bitmap,
    bits: u16,
}

fn bitmap(blip: &Rec) -> Option<Decoded> {
    if blip.kind != 0xF01F {
        return None;
    }
    // One 16-byte UID, two for instance 0x7A9, then a tag byte.
    let uids = if blip.instance == 0x7A9 { 32 } else { 16 };
    dib_bitmap(blip.data.get(uids + 1..)?)
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

/// The cell of a packed 8 × 8, 1-bpp DIB.
#[cfg(test)]
fn dib_mask(dib: &[u8]) -> Option<[u8; 8]> {
    dib_bitmap(dib).filter(|b| b.bits == 1).and_then(|b| b.bitmap.mask())
}

/// A packed DIB (BITMAPINFOHEADER, palette, rows padded to 4 bytes) whose pixels are all palette
/// index 0 or 1.
fn dib_bitmap(dib: &[u8]) -> Option<Decoded> {
    let header = u32_at(dib, 0)?;
    if header < 40 {
        return None;
    }
    let width = u32_at(dib, 4)? as i32;
    let height = u32_at(dib, 8)? as i32;
    let bits = u16_at(dib, 14)?;
    let compression = u32_at(dib, 16)?;
    if width <= 0 || height == 0 || !matches!(bits, 1 | 4 | 8) || compression != 0 {
        return None;
    }
    let (w, h) = (width.unsigned_abs(), height.unsigned_abs());
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return None;
    }
    // biClrUsed 0 means the full palette; more than two entries is not a two-colour bitmap.
    let colours = match u32_at(dib, 32)? {
        0 if bits == 1 => 2,
        n if (1..=2).contains(&n) => n,
        _ => return None,
    };
    let rows = usize::try_from(header.checked_add(colours.checked_mul(4)?)?).ok()?;
    let stride = usize::try_from(u64::from(w).checked_mul(u64::from(bits))?.checked_add(31)? / 32 * 4).ok()?;
    let (wu, hu) = (usize::try_from(w).ok()?, usize::try_from(h).ok()?);
    let mut fg = Vec::with_capacity(wu.checked_mul(hu)?);
    for i in 0..hu {
        // Rows run bottom-up unless the height is negative.
        let row = if height > 0 { hu - 1 - i } else { i };
        let at = rows.checked_add(row.checked_mul(stride)?)?;
        let line = dib.get(at..at.checked_add(stride)?)?;
        for x in 0..wu {
            let bit = x.checked_mul(usize::from(bits))?;
            let byte = *line.get(bit / 8)?;
            let index = (byte >> (8 - usize::from(bits) - bit % 8)) & ((1u16 << bits) - 1) as u8;
            if index > 1 {
                return None;
            }
            // Index 0 pixels take fillColor.
            fg.push(index == 0);
        }
    }
    Some(Decoded { bitmap: Bitmap { width: w, height: h, fg }, bits })
}

/// A PNG (8-bit RGB, no `pHYs`, so 96 dpi) of `bitmap` with its `fillColor` pixels in `fg` and
/// the others in `bg`.
pub fn png(bitmap: &Bitmap, fg: [u8; 3], bg: [u8; 3]) -> Option<Vec<u8>> {
    let w = usize::try_from(bitmap.width).ok()?;
    let mut raw = Vec::with_capacity(w.checked_mul(3)?.checked_add(1)?.checked_mul(usize::try_from(bitmap.height).ok()?)?);
    if w == 0 {
        return None;
    }
    for row in bitmap.fg.chunks(w) {
        raw.push(0); // filter: none
        for &f in row {
            raw.extend_from_slice(if f { &fg } else { &bg });
        }
    }
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = vec![];
    ihdr.extend_from_slice(&bitmap.width.to_be_bytes());
    ihdr.extend_from_slice(&bitmap.height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr)?;
    chunk(&mut out, b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6))?;
    chunk(&mut out, b"IEND", &[])?;
    Some(out)
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) -> Option<()> {
    out.extend_from_slice(&u32::try_from(data.len()).ok()?.to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(out.get(start..)?);
    out.extend_from_slice(&crc.to_be_bytes());
    Some(())
}

/// The CRC-32 a PNG chunk ends with (ISO 3309, reflected polynomial 0xEDB88320).
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// The preset for cell `mask`, and whether the colours swap (the inverted cell matched).
pub fn preset(mask: [u8; 8]) -> (&'static str, bool) {
    let find = |m: [u8; 8]| PRESET_TILES.iter().find(|(_, t)| *t == m).map(|(n, _)| *n);
    if let Some(name) = find(mask) {
        return (name, false);
    }
    if let Some(name) = find(mask.map(|b| !b)) {
        return (name, true);
    }
    // The percentage preset nearest the fillColor coverage; ties take the lower one.
    let set: u32 = mask.iter().map(|b| b.count_ones()).sum();
    let coverage = f64::from(set) * 100.0 / 64.0;
    let mut best = ("pct5", f64::INFINITY);
    for (name, n) in [
        ("pct5", 5.0),
        ("pct10", 10.0),
        ("pct20", 20.0),
        ("pct25", 25.0),
        ("pct30", 30.0),
        ("pct40", 40.0),
        ("pct50", 50.0),
        ("pct60", 60.0),
        ("pct70", 70.0),
        ("pct75", 75.0),
        ("pct80", 80.0),
        ("pct90", 90.0),
    ] {
        let d = (coverage - n).abs();
        if d < best.1 {
            best = (name, d);
        }
    }
    (best.0, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_or_odd_bitmaps_are_refused() {
        assert_eq!(dib_mask(&[]), None);
        assert_eq!(dib_mask(&[40, 0, 0, 0, 8, 0, 0, 0]), None);
        let mut d = vec![0u8; 40];
        d[0] = 40;
        d[4] = 8;
        d[8] = 8;
        d[14] = 1;
        // Header only: the palette and rows are missing.
        assert_eq!(dib_mask(&d), None);
        d[14] = 4;
        d.extend_from_slice(&[0; 40]);
        assert_eq!(dib_mask(&d), None);
        // A huge stated size is refused before any allocation.
        d[4..8].copy_from_slice(&i32::MAX.to_le_bytes());
        d[8..12].copy_from_slice(&i32::MIN.to_le_bytes());
        d[14] = 1;
        assert!(dib_bitmap(&d).is_none());
    }

    #[test]
    fn top_down_rows_and_coverage() {
        let mut d = vec![0u8; 40];
        d[0] = 40;
        d[4] = 8;
        d[8..12].copy_from_slice(&(-8i32).to_le_bytes());
        d[14] = 1;
        d.extend_from_slice(&[0; 8]);
        for r in 0..8u8 {
            d.extend_from_slice(&[!(1 << r), 0, 0, 0]);
        }
        assert_eq!(dib_mask(&d), Some([1, 2, 4, 8, 16, 32, 64, 128]));
        assert_eq!(preset([1, 2, 4, 8, 16, 32, 64, 128]), ("upDiag", false));
        assert_eq!(preset([0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x54]), ("pct50", false));
        assert_eq!(preset([!0x80, 0xFF, !0x08, 0xFF, !0x80, 0xFF, !0x08, 0xFF]), ("pct10", true));
        // 2 of 64 pixels (3.1%): no preset, pct5 is nearest.
        assert_eq!(preset([0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]), ("pct5", false));
    }

    #[test]
    fn png_chunk_crc() {
        // The CRC of an empty IEND chunk, as every PNG ends.
        assert_eq!(crc32(b"IEND"), 0xAE42_6082);
    }
}
