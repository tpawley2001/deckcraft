//! Plain WMFs written by Office 97-2003 (embedded Word documents, charts) often set the outer window,
//! then scale the viewport and set a nested window before the first drawing record, without ever
//! setting a viewport of their own. ScaleViewportExt and OffsetViewportOrg are relative to the
//! viewport the player set up ([MS-WMF] 2.3.5.17, 2.3.5.15), so the player viewport is latched from
//! the outer window before either applies, and the frame stays the outer window.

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

/// META_SETWINDOWORG (y, x).
fn org(x: i32, y: i32) -> Vec<u8> {
    wrec(0x020B, &cat(vec![h16(y), h16(x)]))
}

/// META_SETWINDOWEXT (height, width).
fn ext(w: i32, h: i32) -> Vec<u8> {
    wrec(0x020C, &cat(vec![h16(h), h16(w)]))
}

/// META_POLYGON through the four corners of a box: a mapping probe whose drawn extent is exactly the box
/// (a META_RECTANGLE leaves out its right and bottom edge).
fn poly_box(l: i32, t: i32, r: i32, b: i32) -> Vec<u8> {
    wrec(0x0324, &cat(vec![h16(4), h16(l), h16(t), h16(r), h16(t), h16(r), h16(b), h16(l), h16(b)]))
}

/// The (x0, y0, x1, y1) bounds of the first item's path, in picture units.
fn extent(items: &[Item]) -> (f32, f32, f32, f32) {
    let Some(Item::Path { segs, .. }) = items.first() else { panic!("expected a path: {items:?}") };
    let pts: Vec<(f32, f32)> = segs
        .iter()
        .filter_map(|s| match s {
            Seg::Move(x, y) | Seg::Line(x, y) => Some((*x, *y)),
            _ => None,
        })
        .collect();
    let lo = |f: fn(&(f32, f32)) -> f32| pts.iter().map(f).fold(f32::MAX, f32::min);
    let hi = |f: fn(&(f32, f32)) -> f32| pts.iter().map(f).fold(f32::MIN, f32::max);
    (lo(|p| p.0), lo(|p| p.1), hi(|p| p.0), hi(|p| p.1))
}

fn near(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    [(a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3)].iter().all(|(x, y)| (x - y).abs() < 1e-3)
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

/// META_SCALEWINDOWEXT (yDenom, yNum, xDenom, xNum).
fn scale_win(x_num: i32, x_den: i32, y_num: i32, y_den: i32) -> Vec<u8> {
    wrec(0x0410, &cat(vec![h16(y_den), h16(y_num), h16(x_den), h16(x_num)]))
}

/// META_OFFSETWINDOWORG (yOffset, xOffset).
fn offset_win(x: i32, y: i32) -> Vec<u8> {
    wrec(0x020F, &cat(vec![h16(y), h16(x)]))
}

/// META_OFFSETVIEWPORTORG (yOffset, xOffset).
fn offset_vp(x: i32, y: i32) -> Vec<u8> {
    wrec(0x0211, &cat(vec![h16(y), h16(x)]))
}

/// The bounds of every path item, in order.
fn paths(items: &[Item]) -> Vec<(f32, f32, f32, f32)> {
    items.iter().filter(|i| matches!(i, Item::Path { .. })).map(|i| extent(std::slice::from_ref(i))).collect()
}

fn near_tol(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32), tol: f32) -> bool {
    [(a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3)].iter().all(|(x, y)| (x - y).abs() < tol)
}

/// META_SETVIEWPORTEXT (height, width).
fn vp_ext(w: i32, h: i32) -> Vec<u8> {
    wrec(0x020E, &cat(vec![h16(h), h16(w)]))
}

/// The nested-picture shape: outer window, SaveDC, MM_ANISOTROPIC, a viewport scale, the nested
/// window, then the first drawing record.
fn nested(xn: i32, xd: i32, yn: i32, yd: i32, worg: (i32, i32), r: [i32; 4]) -> crate::Picture {
    parse(&plain_wmf(&[
        ext(1000, 500),
        save(),
        map_mode(8),
        scale_vp(xn, xd, yn, yd),
        org(worg.0, worg.1),
        ext(200, 100),
        poly_box(r[0], r[1], r[2], r[3]),
    ]))
    .unwrap()
}

#[test]
fn half_scale_keeps_the_outer_frame() {
    let p = nested(1, 2, 1, 2, (0, 0), [0, 0, 200, 100]);
    assert_eq!((p.width, p.height), (1000.0, 500.0));
    let r = paths(&p.items);
    assert!(near_tol(r[0], (0.0, 0.0, 500.0, 250.0), 0.5), "{r:?}");
}

#[test]
fn uneven_scale_keeps_the_outer_frame() {
    let p = nested(3, 4, 1, 5, (0, 0), [0, 0, 200, 100]);
    assert_eq!((p.width, p.height), (1000.0, 500.0));
    let r = paths(&p.items);
    assert!(near_tol(r[0], (0.0, 0.0, 750.0, 100.0), 0.5), "{r:?}");
}

#[test]
fn offset_viewport_before_drawing_keeps_the_outer_frame() {
    let p = parse(&plain_wmf(&[ext(1000, 500), offset_vp(10, 20), poly_box(0, 0, 100, 100)])).unwrap();
    assert_eq!((p.width, p.height), (1000.0, 500.0));
    let r = paths(&p.items);
    assert!(near_tol(r[0], (10.0, 20.0, 110.0, 120.0), 0.5), "{r:?}");
}

#[test]
fn no_scale_is_unchanged() {
    let p = parse(&plain_wmf(&[ext(1000, 500), poly_box(0, 0, 100, 100)])).unwrap();
    assert_eq!((p.width, p.height), (1000.0, 500.0));
    let r = paths(&p.items);
    assert!(near_tol(r[0], (0.0, 0.0, 100.0, 100.0), 0.5), "{r:?}");
}

#[test]
fn own_viewport_is_unchanged() {
    // Pinned from the player before the pre-draw latch existed: the file's own viewport is scaled.
    let p = parse(&plain_wmf(&[ext(1000, 500), vp_ext(400, 200), scale_vp(1, 2, 1, 2), poly_box(0, 0, 200, 100)])).unwrap();
    assert_eq!((p.width, p.height), (200.0, 100.0));
    let r = paths(&p.items);
    assert!(near_tol(r[0], (0.0, 0.0, 40.0, 20.0), 0.5), "{r:?}");
}

#[test]
fn nested_window_origin_does_not_shift_the_nested_picture() {
    // Measured on PowerPoint's PDF of a deck with this record shape (outer window 1256 x 1024, nested
    // origin (-400, -91)): the nested logical point (798, 449) lands at outer (271, 152), i.e. the
    // nested picture's logical (0, 0) sits at the outer origin, not shifted by its window origin.
    // Here: viewport 500 x 250 for a 200 x 100 nested window, 2.5 device units per logical unit.
    let p = nested(1, 2, 1, 2, (-100, -50), [0, 0, 20, 10]);
    assert_eq!((p.width, p.height), (1000.0, 500.0));
    let r = paths(&p.items);
    assert!(near_tol(r[0], (0.0, 0.0, 50.0, 25.0), 0.5), "{r:?}");
}

#[test]
fn office_word_preview_shape() {
    // The record shape of a real Word preview (scale 984/1256, 273/1024; nested window 2893 x 801).
    let p = parse(&plain_wmf(&[
        org(0, 0),
        ext(1256, 1024),
        save(),
        map_mode(8),
        scale_vp(984, 1256, 273, 1024),
        org(-400, -91),
        ext(2893, 801),
        poly_box(798, 449, 1350, 500),
    ]))
    .unwrap();
    assert_eq!((p.width, p.height), (1256.0, 1024.0));
    let r = paths(&p.items);
    let (sx, sy) = (984.0 / 2893.0, 273.0 / 801.0);
    assert!(near_tol(r[0], (798.0 * sx, 449.0 * sy, 1350.0 * sx, 500.0 * sy), 0.5), "{r:?}");
}
