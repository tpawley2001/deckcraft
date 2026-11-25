//! A placeable WMF plays into a device viewport of whole pixels at 96 dpi of its native size, and every
//! META_SCALEVIEWPORTEXT ([MS-WMF] 2.3.5.17) truncates the scaled extent to whole pixels (measured on
//! PowerPoint's PDFs: nested Office pictures draw slightly smaller than a float mapping, small ones most).
//! Expected values: px = trunc(px * num / den), points = px * 0.75.

#![allow(dead_code)]

use crate::{Item, Seg, parse};

fn h16(v: i32) -> Vec<u8> {
    (v as i16).to_le_bytes().to_vec()
}

fn cat(parts: Vec<Vec<u8>>) -> Vec<u8> {
    parts.concat()
}

/// One WMF record: size in words, function, parameters (padded to a word boundary).
fn wrec(func: u16, params: &[u8]) -> Vec<u8> {
    let mut p = params.to_vec();
    if !p.len().is_multiple_of(2) {
        p.push(0);
    }
    let words = ((6 + p.len()) / 2) as u32;
    let mut v = words.to_le_bytes().to_vec();
    v.extend(func.to_le_bytes());
    v.extend(p);
    v
}

/// A plain WMF: the 9-word standard header, the records and an end-of-file record.
fn plain_wmf(records: &[Vec<u8>]) -> Vec<u8> {
    let body: Vec<u8> = records.concat();
    let eof = wrec(0, &[]);
    let total = (18 + body.len() + eof.len()) / 2;
    let mut f = Vec::new();
    f.extend(1u16.to_le_bytes());
    f.extend(9u16.to_le_bytes());
    f.extend(0x300u16.to_le_bytes());
    f.extend((total as u32).to_le_bytes());
    f.extend(16u16.to_le_bytes());
    f.extend(0u32.to_le_bytes());
    f.extend(0u16.to_le_bytes());
    f.extend(body);
    f.extend(eof);
    f
}

/// A WMF with the placeable header (bbox left, top, right, bottom; `inch` units per inch).
fn placeable(records: &[Vec<u8>], bb: [i32; 4], inch: u16) -> Vec<u8> {
    let mut f = 0x9AC6_CDD7u32.to_le_bytes().to_vec();
    f.extend(0u16.to_le_bytes());
    for v in bb {
        f.extend(h16(v));
    }
    f.extend(inch.to_le_bytes());
    f.extend(0u32.to_le_bytes());
    let mut x: u16 = 0;
    for w in f.chunks(2) {
        x ^= u16::from_le_bytes([w[0], w[1]]);
    }
    f.extend(x.to_le_bytes());
    f.extend(plain_wmf(records));
    f
}

/// META_SETWINDOWORG (y, x).
fn org(x: i32, y: i32) -> Vec<u8> {
    wrec(0x020B, &cat(vec![h16(y), h16(x)]))
}

/// META_SETWINDOWEXT (height, width).
fn ext(w: i32, h: i32) -> Vec<u8> {
    wrec(0x020C, &cat(vec![h16(h), h16(w)]))
}

/// META_SETMAPMODE.
fn map_mode(m: i32) -> Vec<u8> {
    wrec(0x0103, &h16(m))
}

/// META_SAVEDC.
fn save() -> Vec<u8> {
    wrec(0x001E, &[])
}

/// META_RESTOREDC(-1).
fn restore() -> Vec<u8> {
    wrec(0x0127, &h16(-1))
}

/// META_SCALEVIEWPORTEXT (yDenom, yNum, xDenom, xNum).
fn scale_vp(x_num: i32, x_den: i32, y_num: i32, y_den: i32) -> Vec<u8> {
    wrec(0x0412, &cat(vec![h16(y_den), h16(y_num), h16(x_den), h16(x_num)]))
}

/// META_POLYGON through the four corners of a box (polygons have no excluded edge).
fn poly_box(l: i32, t: i32, r: i32, b: i32) -> Vec<u8> {
    wrec(0x0324, &cat(vec![h16(4), h16(l), h16(t), h16(r), h16(t), h16(r), h16(b), h16(l), h16(b)]))
}

/// The bounds of every path item, in order.
fn paths(items: &[Item]) -> Vec<(f32, f32, f32, f32)> {
    items
        .iter()
        .filter_map(|i| match i {
            Item::Path { segs, .. } => {
                let pts: Vec<(f32, f32)> = segs
                    .iter()
                    .filter_map(|s| match s {
                        Seg::Move(x, y) | Seg::Line(x, y) => Some((*x, *y)),
                        _ => None,
                    })
                    .collect();
                let lo = |f: fn(&(f32, f32)) -> f32| pts.iter().map(f).fold(f32::MAX, f32::min);
                let hi = |f: fn(&(f32, f32)) -> f32| pts.iter().map(f).fold(f32::MIN, f32::max);
                Some((lo(|p| p.0), lo(|p| p.1), hi(|p| p.0), hi(|p| p.1)))
            }
            _ => None,
        })
        .collect()
}

fn near_tol(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32), tol: f32) -> bool {
    [(a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3)].iter().all(|(x, y)| (x - y).abs() < tol)
}

fn one(p: &crate::Picture) -> Vec<(f32, f32, f32, f32)> {
    paths(&p.items)
}

#[test]
fn one_level_truncates_the_viewport() {
    // 1500 x 1500 at 1440/in = 75 pt = 100 px. 100 * 2 / 3 = 66.67 -> 66 px = 49.5 pt (float: 50 pt).
    let recs = [ext(1500, 1500), save(), map_mode(8), scale_vp(2, 3, 2, 3), ext(1000, 1000), poly_box(0, 0, 1000, 1000)];
    let p = parse(&placeable(&recs, [0, 0, 1500, 1500], 1440)).unwrap();
    assert_eq!((p.width, p.height), (75.0, 75.0));
    let r = one(&p);
    assert!(near_tol(r[0], (0.0, 0.0, 49.5, 49.5), 0.05), "{r:?}");
}

#[test]
fn two_levels_truncate_each_step_and_restore_undoes_them() {
    // 100 -> 66 -> 33 px: 24.75 pt (float: 25 pt). After both RestoreDCs the outer window fills the frame.
    let recs = [
        ext(1500, 1500),
        save(),
        map_mode(8),
        scale_vp(2, 3, 2, 3),
        ext(1000, 1000),
        save(),
        map_mode(8),
        scale_vp(1, 2, 1, 2),
        ext(500, 500),
        poly_box(0, 0, 500, 500),
        restore(),
        restore(),
        poly_box(0, 0, 1500, 1500),
    ];
    let p = parse(&placeable(&recs, [0, 0, 1500, 1500], 1440)).unwrap();
    let r = one(&p);
    assert_eq!(r.len(), 2, "{r:?}");
    assert!(near_tol(r[0], (0.0, 0.0, 24.75, 24.75), 0.05), "{r:?}");
    assert!(near_tol(r[1], (0.0, 0.0, 75.0, 75.0), 0.05), "{r:?}");
}

#[test]
fn uneven_axes_truncate_separately() {
    // 1500 x 900 at 1440/in = 75 x 45 pt = 100 x 60 px. x: 100 * 2 / 3 -> 66 px = 49.5 pt;
    // y: 60 * 5 / 7 = 42.86 -> 42 px = 31.5 pt.
    let recs = [ext(1500, 900), save(), map_mode(8), scale_vp(2, 3, 5, 7), ext(1000, 600), poly_box(0, 0, 1000, 600)];
    let p = parse(&placeable(&recs, [0, 0, 1500, 900], 1440)).unwrap();
    assert_eq!((p.width, p.height), (75.0, 45.0));
    let r = one(&p);
    assert!(near_tol(r[0], (0.0, 0.0, 49.5, 31.5), 0.05), "{r:?}");
}

#[test]
fn whole_pixel_scale_is_unchanged() {
    // Guard: 100 * 3 / 4 = 75 px exactly = 56.25 pt, as today.
    let recs = [ext(1500, 1500), save(), map_mode(8), scale_vp(3, 4, 3, 4), ext(1125, 1125), poly_box(0, 0, 1125, 1125)];
    let p = parse(&placeable(&recs, [0, 0, 1500, 1500], 1440)).unwrap();
    let r = one(&p);
    assert!(near_tol(r[0], (0.0, 0.0, 56.25, 56.25), 0.05), "{r:?}");
}

#[test]
fn deep_office_chain_shrinks() {
    // The measured file's shape: bounds 5936 x 3680 at 576/in (742 x 460 pt = 989 x 613 px), then 34 levels
    // of ScaleViewportExt((W - 8) / W, (H - 8) / H) + SetWindowExt(W - 8, H - 8). Truncating each step ends at
    // 921 x 545 px for the 5664 x 3408 window, so the half-window probe is 345.375 x 204.375 pt
    // (float: 354 x 213 pt).
    let mut recs = vec![ext(5936, 3680)];
    let (mut w, mut h) = (5936, 3680);
    for _ in 0..34 {
        recs.extend([save(), map_mode(8), scale_vp(w - 8, w, h - 8, h), ext(w - 8, h - 8)]);
        w -= 8;
        h -= 8;
    }
    recs.push(poly_box(0, 0, w / 2, h / 2));
    let p = parse(&placeable(&recs, [0, 0, 5936, 3680], 576)).unwrap();
    assert_eq!((p.width, p.height), (742.0, 460.0));
    let r = one(&p);
    assert!(near_tol(r[0], (0.0, 0.0, 345.375, 204.375), 0.05), "{r:?}");
}

#[test]
fn plain_wmf_keeps_the_float_mapping() {
    // No placeable header: unchanged (the frame is the outer window in logical units).
    let recs = [ext(1500, 1500), save(), map_mode(8), scale_vp(2, 3, 2, 3), ext(1000, 1000), poly_box(0, 0, 1000, 1000)];
    let p = parse(&plain_wmf(&recs)).unwrap();
    let r = one(&p);
    assert!(near_tol(r[0], (0.0, 0.0, 1000.0, 1000.0), 0.5), "{r:?}");
}
