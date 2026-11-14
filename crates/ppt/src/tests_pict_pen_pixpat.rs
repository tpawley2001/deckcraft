//! Colour pixel patterns (PnPixPat, FillPixPat, BkPixPat) give the paint, fill and erase verbs
//! their colour, drawn solid: Excel-for-Mac table cells and chart areas set their colour this
//! way.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::{be16, op, parsed, paths, pict, rect, rgb};

/// The colour of a 16-bit-per-component RGB triple as RGBA.
fn rgba(c: [u16; 3]) -> [u8; 4] {
    [(c[0] >> 8) as u8, (c[1] >> 8) as u8, (c[2] >> 8) as u8, 255]
}

/// A dither PixPat (patType 2) with the usual 50% grey pat1Data and an RGBColor.
fn dither(v: &mut Vec<u8>, code: u16, c: [u16; 3]) {
    op(v, code, &[]);
    be16(v, 2);
    v.extend_from_slice(&[0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x59]);
    for x in c {
        be16(v, x);
    }
}

/// A full PixPat (patType 1): an 8x8 8-bit pixmap, unpacked rows, every pixel index 1 of a
/// colour table whose entry 1 is `c`.
fn full_8bit(v: &mut Vec<u8>, code: u16, c: [u16; 3]) {
    op(v, code, &[]);
    be16(v, 1);
    v.extend_from_slice(&[0xFF; 8]);
    be16(v, 0x8000 | 8); // rowBytes 8: packed rows
    rect(v, 0, 0, 8, 8);
    be16(v, 0); // pmVersion
    be16(v, 0); // packType
    v.extend_from_slice(&[0; 12]); // packSize, hRes, vRes
    be16(v, 0); // pixelType
    be16(v, 8); // pixelSize
    be16(v, 1); // cmpCount
    be16(v, 8); // cmpSize
    v.extend_from_slice(&[0; 12]); // planeBytes, pmTable, pmReserved
    v.extend_from_slice(&[0; 6]); // ctSeed, ctFlags
    be16(v, 1); // two entries
    for (i, e) in [[0u16; 3], c].iter().enumerate() {
        be16(v, i as u16);
        for x in e {
            be16(v, *x);
        }
    }
    for _ in 0..8 {
        v.extend_from_slice(&[2, 0xF9, 1]); // count 2: a run of 8 index-1 bytes
    }
}

const GREEN: [u16; 3] = [0, 0xFFFF, 0];
const RED: [u16; 3] = [0xFFFF, 0, 0];

/// The fill of the first path drawn.
fn first_fill(body: impl FnOnce(&mut Vec<u8>)) -> Option<[u8; 4]> {
    let p = parsed(&pict(100, 100, body));
    paths(&p).first().expect("a path").0
}

fn paint_rect(v: &mut Vec<u8>, code: u16) {
    op(v, code, &[]);
    rect(v, 10, 10, 50, 50);
}

#[test]
fn pen_pixpat_colours_paint_rect() {
    let fill = first_fill(|v| {
        rgb(v, 0x001A, 0xFFFF, 0xFFFF, 0xFFFF);
        dither(v, 0x0013, GREEN);
        paint_rect(v, 0x0031);
    });
    assert_eq!(fill, Some(rgba(GREEN)));
}

#[test]
fn foreground_colour_does_not_clear_the_pixpat() {
    let fill = first_fill(|v| {
        dither(v, 0x0013, RED);
        rgb(v, 0x001A, 0, 0, 0);
        paint_rect(v, 0x0031);
    });
    assert_eq!(fill, Some(rgba(RED)));
}

#[test]
fn classic_pen_pattern_clears_the_pixpat() {
    let fill = first_fill(|v| {
        dither(v, 0x0013, RED);
        op(v, 0x0009, &[0xFF; 8]);
        rgb(v, 0x001A, 0, 0, 0xFFFF);
        paint_rect(v, 0x0031);
    });
    assert_eq!(fill, Some([0, 0, 255, 255]));
}

#[test]
fn fill_pixpat_colours_fill_rect() {
    let fill = first_fill(|v| {
        dither(v, 0x0014, [0xFFFF, 0xFFFF, 0]);
        paint_rect(v, 0x0034);
    });
    assert_eq!(fill, Some([255, 255, 0, 255]));
}

#[test]
fn classic_fill_pattern_clears_the_fill_pixpat() {
    let fill = first_fill(|v| {
        dither(v, 0x0014, [0xFFFF, 0xFFFF, 0]);
        op(v, 0x000A, &[0xFF; 8]);
        paint_rect(v, 0x0034);
    });
    assert_eq!(fill, Some([0, 0, 0, 255]));
}

#[test]
fn background_pixpat_colours_erase_rect() {
    let fill = first_fill(|v| {
        dither(v, 0x0012, [0xCCCC, 0xFFFF, 0xFFFF]);
        paint_rect(v, 0x0032);
    });
    assert_eq!(fill, Some([0xCC, 255, 255, 255]));
}

#[test]
fn classic_background_pattern_clears_the_background_pixpat() {
    let fill = first_fill(|v| {
        dither(v, 0x0012, [0xCCCC, 0xFFFF, 0xFFFF]);
        op(v, 0x0002, &[0; 8]);
        paint_rect(v, 0x0032);
    });
    assert_eq!(fill, Some([255, 255, 255, 255]));
}

#[test]
fn pen_pixpat_colours_frame_rect() {
    let p = parsed(&pict(100, 100, |v| {
        dither(v, 0x0013, GREEN);
        op(v, 0x0007, &[0, 2, 0, 2]);
        paint_rect(v, 0x0030);
    }));
    let ps = paths(&p);
    assert_eq!(ps[0].0, None);
    assert_eq!(ps[0].1.map(|s| s.0), Some(rgba(GREEN)));
}

#[test]
fn pen_pixpat_colours_paint_poly() {
    let fill = first_fill(|v| {
        dither(v, 0x0013, GREEN);
        op(v, 0x0071, &[]);
        be16(v, 2 + 8 + 3 * 4);
        rect(v, 10, 10, 50, 50);
        for (y, x) in [(10i16, 10i16), (50, 10), (50, 50)] {
            be16(v, y as u16);
            be16(v, x as u16);
        }
    });
    assert_eq!(fill, Some(rgba(GREEN)));
}

#[test]
fn without_a_pixpat_paint_uses_the_foreground_colour() {
    let fill = first_fill(|v| {
        rgb(v, 0x001A, 0x3333, 0x6666, 0x9999);
        paint_rect(v, 0x0031);
    });
    assert_eq!(fill, Some([0x33, 0x66, 0x99, 255]));
}

#[test]
fn full_pixpat_paints_the_average_of_its_pixels() {
    let fill = first_fill(|v| {
        rgb(v, 0x001A, 0xFFFF, 0xFFFF, 0xFFFF);
        full_8bit(v, 0x0013, [0x1111, 0x2222, 0x3333]);
        paint_rect(v, 0x0031);
    });
    assert_eq!(fill, Some([0x11, 0x22, 0x33, 255]));
}

#[test]
fn pixpat_colour_survives_a_clip_change() {
    let fill = first_fill(|v| {
        dither(v, 0x0013, GREEN);
        op(v, 0x0001, &[]);
        be16(v, 10);
        rect(v, 5, 5, 60, 60);
        paint_rect(v, 0x0031);
    });
    assert_eq!(fill, Some(rgba(GREEN)));
}

#[test]
fn truncated_pixpat_keeps_what_was_drawn() {
    let mut v = vec![];
    be16(&mut v, 0);
    rect(&mut v, 0, 0, 100, 100);
    be16(&mut v, 0x0011);
    be16(&mut v, 0x02FF);
    be16(&mut v, 0x0C00);
    v.extend_from_slice(&[0; 24]);
    paint_rect(&mut v, 0x0031);
    let whole = {
        let mut w = v.clone();
        full_8bit(&mut w, 0x0013, GREEN);
        w
    };
    for cut in v.len() + 1..whole.len() {
        let p = crate::pict::to_picture(&whole[..cut]).expect("the rect still draws");
        assert_eq!(p.ext, "emf");
    }
}
