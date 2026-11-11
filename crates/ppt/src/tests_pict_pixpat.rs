//! Acceptance tests: QuickDraw pixel-pattern opcodes (0x0012-0x0014) and a repeated VersionOp are
//! skipped, so the bitmap after them still draws.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::{BLUE, GREEN, RED, WHITE, be16, be32, bmp_of, direct_2x2, end, header, pixmap, to_picture};

const PICTURE: [[u8; 3]; 4] = [RED, GREEN, BLUE, WHITE];

/// A dither pattern: patType 2, pat1Data, RGBColor.
fn dither(v: &mut Vec<u8>, op: u16) {
    be16(v, op);
    be16(v, 2);
    v.extend_from_slice(&[0xAA; 8]);
    for c in [0xFFFFu16, 0x8000, 0x0000] {
        be16(v, c);
    }
}

/// A colour table of `colours` (16-bit components).
fn color_table(v: &mut Vec<u8>, colours: &[[u16; 3]]) {
    be32(v, 0); // ctSeed
    be16(v, 0); // ctFlags
    be16(v, u16::try_from(colours.len() - 1).unwrap()); // ctSize
    for (i, c) in colours.iter().enumerate() {
        be16(v, u16::try_from(i).unwrap());
        for x in c {
            be16(v, *x);
        }
    }
}

/// A full-colour 8x8 1-bit pattern: rowBytes 1 (< 8) so the 8 rows are stored unpacked.
fn full_1bit(v: &mut Vec<u8>, op: u16) {
    be16(v, op);
    be16(v, 1);
    v.extend_from_slice(&[0x55; 8]);
    pixmap(v, 1, 8, 8, 0, 0, 1, 1, 1);
    color_table(v, &[[0xFFFF; 3], [0; 3]]);
    v.extend_from_slice(&[0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55]);
}

/// A full-colour 16x2 8-bit pattern: rowBytes 16 (>= 8) so each row is PackBits with a u8 count.
fn full_8bit_packed(v: &mut Vec<u8>, op: u16) {
    be16(v, op);
    be16(v, 1);
    v.extend_from_slice(&[0; 8]);
    pixmap(v, 16, 16, 2, 0, 0, 8, 1, 8);
    color_table(v, &[[0xFFFF, 0, 0], [0, 0, 0xFFFF]]);
    for row in 0..2u8 {
        let mut packed = vec![15u8]; // literal run of 16 bytes
        packed.extend((0..16u8).map(|x| (x + row) % 2));
        v.push(u8::try_from(packed.len()).unwrap());
        v.extend_from_slice(&packed);
    }
}

fn picture_after(prefix: impl Fn(&mut Vec<u8>)) -> Vec<u8> {
    let mut v = header(2, 2);
    prefix(&mut v);
    direct_2x2(&mut v, 0, 0);
    end(v)
}

#[test]
fn dither_pen_pattern_is_skipped() {
    assert_eq!(bmp_of(&picture_after(|v| dither(v, 0x0013))).2, PICTURE);
}

#[test]
fn full_colour_unpacked_fill_pattern_is_skipped() {
    assert_eq!(bmp_of(&picture_after(|v| full_1bit(v, 0x0014))).2, PICTURE);
}

#[test]
fn full_colour_packed_background_pattern_is_skipped() {
    assert_eq!(bmp_of(&picture_after(|v| full_8bit_packed(v, 0x0012))).2, PICTURE);
}

#[test]
fn all_three_patterns_in_a_row_are_skipped() {
    let p = picture_after(|v| {
        dither(v, 0x0012);
        full_1bit(v, 0x0013);
        full_8bit_packed(v, 0x0014);
    });
    assert_eq!(bmp_of(&p).2, PICTURE);
}

#[test]
fn version_opcode_after_the_header_is_skipped() {
    let p = picture_after(|v| {
        be16(v, 0x0011);
        be16(v, 0x02FF);
    });
    assert_eq!(bmp_of(&p).2, PICTURE);
}

#[test]
fn truncated_patterns_do_not_panic() {
    for cut in 1..60 {
        let mut v = header(2, 2);
        full_8bit_packed(&mut v, 0x0014);
        let keep = v.len() - cut.min(v.len() - 40);
        v.truncate(keep);
        let _ = to_picture(&v);
    }
}
