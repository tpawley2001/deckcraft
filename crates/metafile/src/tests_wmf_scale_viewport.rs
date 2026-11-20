//! META_SCALEVIEWPORTEXT, META_SCALEWINDOWEXT, META_OFFSETWINDOWORG and META_OFFSETVIEWPORTORG change
//! the mapping ([MS-WMF] 2.3.5) the way GDI's ScaleViewportExtEx etc. do. Writers use them to place a
//! nested picture inside the outer one; the outer frame (the latched player viewport) stays the same.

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

#[test]
fn scaled_viewport_places_a_nested_picture_and_restore_undoes_it() {
    let p = parse(&plain_wmf(&[
        map_mode(8),
        org(0, 0),
        ext(200, 100),
        poly_box(0, 0, 200, 100),
        save(),
        scale_vp(1, 2, 1, 4),
        poly_box(0, 0, 200, 100),
        restore(),
        poly_box(0, 0, 200, 100),
    ]))
    .unwrap();
    assert_eq!((p.width, p.height), (200.0, 100.0));
    let r = paths(&p.items);
    assert_eq!(r.len(), 3, "{r:?}");
    assert!(near(r[0], (0.0, 0.0, 200.0, 100.0)), "{r:?}");
    assert!(near(r[1], (0.0, 0.0, 100.0, 25.0)), "nested rect in the scaled viewport: {r:?}");
    assert!(near(r[2], (0.0, 0.0, 200.0, 100.0)), "RestoreDC undoes the scale: {r:?}");
}

#[test]
fn scaled_window_shrinks_later_drawing() {
    let p = parse(&plain_wmf(&[ext(200, 100), poly_box(0, 0, 200, 100), scale_win(2, 1, 2, 1), poly_box(0, 0, 400, 200)])).unwrap();
    assert_eq!((p.width, p.height), (200.0, 100.0));
    let r = paths(&p.items);
    assert!(near(r[1], (0.0, 0.0, 200.0, 100.0)), "{r:?}");
}

#[test]
fn offset_window_origin_moves_the_window() {
    let p = parse(&plain_wmf(&[ext(200, 100), poly_box(0, 0, 10, 10), offset_win(50, 25), poly_box(50, 25, 150, 75)])).unwrap();
    let r = paths(&p.items);
    assert!(near(r[1], (0.0, 0.0, 100.0, 50.0)), "{r:?}");
}

#[test]
fn offset_viewport_origin_moves_in_device_units() {
    let p = parse(&plain_wmf(&[ext(200, 100), poly_box(0, 0, 10, 10), offset_vp(10, 20), poly_box(0, 0, 10, 10)])).unwrap();
    let r = paths(&p.items);
    assert!(near(r[1], (10.0, 20.0, 20.0, 30.0)), "{r:?}");
}

#[test]
fn zero_denominator_is_ignored() {
    // Guard: a broken scale record leaves the mapping alone.
    let p =
        parse(&plain_wmf(&[ext(200, 100), poly_box(0, 0, 10, 10), scale_vp(1, 0, 1, 0), scale_win(1, 0, 3, 0), poly_box(0, 0, 200, 100)])).unwrap();
    assert_eq!((p.width, p.height), (200.0, 100.0));
    let r = paths(&p.items);
    assert!(near(r[1], (0.0, 0.0, 200.0, 100.0)), "{r:?}");
}

#[test]
fn office_nested_banner_lands_at_the_bottom_and_keeps_the_frame() {
    // The record sequence of a real .ppt master picture (no placeable header). The file never restores
    // the nested state, so the frame must stay the latched outer viewport, not the scaled one.
    let p = parse(&plain_wmf(&[
        org(2, 2),
        ext(5771, 4331),
        poly_box(2, 2, 5773, 4333),
        save(),
        map_mode(8),
        scale_vp(5759, 5760, 1307, 4320),
        ext(1, 1),
        map_mode(8),
        ext(1, 1),
        ext(3312, 751),
        org(-1, -1741),
        poly_box(2, 7, 3305, 521),
    ]))
    .unwrap();
    assert_eq!((p.width, p.height), (5771.0, 4331.0));
    let r = paths(&p.items);
    assert_eq!(r.len(), 2, "{r:?}");
    // (x + 1) * 5771 * 5759/5760 / 3312, (y + 1741) * 4331 * 1307/4320 / 751
    assert!(near_tol(r[1], (5.226, 3049.871, 5759.545, 3946.687), 0.05), "{r:?}");
}
