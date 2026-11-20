//! Office 97-2003 embeds a picture inside a plain WMF: outer window, SaveDC, MM_ANISOTROPIC, a viewport
//! scale, the nested window, then a second SaveDC that sets the nested window origin again before the
//! first drawing record. PowerPoint plays the nested window through the normal mapping there: the
//! nested picture fills the scaled viewport (measured on PowerPoint's PDF of a .ppt whose master logo
//! has exactly this record shape: outer window (161, 62) 668 x 548, scale 660/668 x 540/548, nested
//! window (54, 48) 144 x 118; the logo fills its picture frame).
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

/// The record shape of the measured logo, then `draw`.
fn office_logo(draw: Vec<u8>) -> crate::Picture {
    parse(&plain_wmf(&[
        org(161, 62),
        ext(668, 548),
        save(),
        map_mode(8),
        scale_vp(660, 668, 540, 548),
        org(54, 48),
        ext(144, 118),
        ext(144, 118),
        save(),
        org(54, 48),
        draw,
        restore(),
        restore(),
    ]))
    .unwrap()
}

#[test]
fn nested_logo_keeps_the_outer_frame() {
    let p = office_logo(poly_box(54, 48, 198, 166));
    assert_eq!((p.width, p.height), (668.0, 548.0));
}

#[test]
fn nested_logo_fills_the_scaled_viewport() {
    // The nested window (54, 48)-(198, 166) onto the viewport 668 x 548 scaled by 660/668 x 540/548.
    let p = office_logo(poly_box(54, 48, 198, 166));
    let r = paths(&p.items);
    assert!(near_tol(r[0], (0.0, 0.0, 660.0, 540.0), 0.5), "{r:?}");
}

#[test]
fn nested_logo_inner_point_maps_through_the_nested_window() {
    // Nested (126, 107) is the window's centre: device (330, 270).
    let p = office_logo(poly_box(54, 48, 126, 107));
    let r = paths(&p.items);
    assert!(near_tol(r[0], (0.0, 0.0, 330.0, 270.0), 0.5), "{r:?}");
}
