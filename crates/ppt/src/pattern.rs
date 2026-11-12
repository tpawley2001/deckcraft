//! Pattern fills (`fillType` 1, [MS-ODRAW] 2.4.15 MSOFILLTYPE): the `fillBlip` is an 8 × 8,
//! one-bit-per-pixel DIB (an OfficeArtBlipDIB, 2.2.47) whose palette index 0 pixels take
//! `fillColor` and index 1 pixels `fillBackColor`. They import as the DrawingML preset pattern
//! ([ECMA-376] 20.1.10.51) with the same cell, or the nearest percentage preset.

use crate::record::Rec;
use deckcraft_model::pattern::PRESET_TILES;

/// The pattern cell of a blip: byte `y` is row `y` from the top, bit 7 the leftmost pixel, a set
/// bit a pixel that takes `fillColor`. `None` unless it is an 8 × 8, 1-bpp, uncompressed DIB.
pub fn mask(blip: &Rec) -> Option<[u8; 8]> {
    if blip.kind != 0xF01F {
        return None;
    }
    // One 16-byte UID, two for instance 0x7A9, then a tag byte.
    let uids = if blip.instance == 0x7A9 { 32 } else { 16 };
    dib_mask(blip.data.get(uids + 1..)?)
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

/// The cell of a packed DIB (BITMAPINFOHEADER, palette, rows padded to 4 bytes).
fn dib_mask(dib: &[u8]) -> Option<[u8; 8]> {
    let header = u32_at(dib, 0)?;
    if header < 40 {
        return None;
    }
    let width = u32_at(dib, 4)? as i32;
    let height = u32_at(dib, 8)? as i32;
    let bits = u16_at(dib, 14)?;
    let compression = u32_at(dib, 16)?;
    if width != 8 || height.unsigned_abs() != 8 || bits != 1 || compression != 0 {
        return None;
    }
    let colours = match u32_at(dib, 32)? {
        0 => 2,
        n if n <= 2 => n,
        _ => return None,
    };
    let rows = usize::try_from(header.checked_add(colours.checked_mul(4)?)?).ok()?;
    let mut out = [0u8; 8];
    for (i, slot) in out.iter_mut().enumerate() {
        // Rows run bottom-up unless the height is negative.
        let row = if height > 0 { 7 - i } else { i };
        let byte = *dib.get(rows.checked_add(row.checked_mul(4)?)?)?;
        // Index 0 pixels (clear bits) take fillColor.
        *slot = !byte;
    }
    Some(out)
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
}
