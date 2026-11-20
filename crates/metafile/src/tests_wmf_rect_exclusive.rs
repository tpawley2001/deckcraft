//! META_RECTANGLE and META_ELLIPSE leave out the right and bottom edge (GDI compatible mode): the figure
//! covers left..right-1, top..bottom-1, as PowerPoint draws WMF chart markers ([MS-WMF] 2.3.3.17, 2.3.3.3).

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

/// META_RECTANGLE (bottom, right, top, left).
fn rect(l: i32, t: i32, r: i32, b: i32) -> Vec<u8> {
    wrec(0x041B, &cat(vec![h16(b), h16(r), h16(t), h16(l)]))
}

/// The (x0, y0, x1, y1) bounds of the first item's path, in picture units.
fn extent(items: &[Item]) -> (f32, f32, f32, f32) {
    let Some(Item::Path { segs, .. }) = items.first() else { panic!("expected a path: {items:?}") };
    let pts: Vec<(f32, f32)> = segs
        .iter()
        .flat_map(|s| match s {
            Seg::Move(x, y) | Seg::Line(x, y) => vec![(*x, *y)],
            Seg::Cubic(_, _, _, _, x, y) => vec![(*x, *y)],
            Seg::Close => vec![],
        })
        .collect();
    let lo = |f: fn(&(f32, f32)) -> f32| pts.iter().map(f).fold(f32::MAX, f32::min);
    let hi = |f: fn(&(f32, f32)) -> f32| pts.iter().map(f).fold(f32::MIN, f32::max);
    (lo(|p| p.0), lo(|p| p.1), hi(|p| p.0), hi(|p| p.1))
}

fn near(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    [(a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3)].iter().all(|(x, y)| (x - y).abs() < 1e-3)
}

/// A WMF with the placeable header (bbox left, top, right, bottom; 1440 units per inch).
fn placeable(records: &[Vec<u8>], bb: [i32; 4]) -> Vec<u8> {
    let mut f = 0x9AC6_CDD7u32.to_le_bytes().to_vec();
    f.extend(0u16.to_le_bytes());
    for v in bb {
        f.extend(h16(v));
    }
    f.extend(1440u16.to_le_bytes());
    f.extend(0u32.to_le_bytes());
    let mut x: u16 = 0;
    for w in f.chunks(2) {
        x ^= u16::from_le_bytes([w[0], w[1]]);
    }
    f.extend(x.to_le_bytes());
    f.extend(plain_wmf(records));
    f
}

/// META_SETMAPMODE.
fn map_mode(m: i32) -> Vec<u8> {
    wrec(0x0103, &h16(m))
}

/// META_ELLIPSE (bottom, right, top, left).
fn ellipse(l: i32, t: i32, r: i32, b: i32) -> Vec<u8> {
    wrec(0x0418, &cat(vec![h16(b), h16(r), h16(t), h16(l)]))
}

/// META_POLYGON through the four corners of a box (polygons have no excluded edge).
fn boxpoly(l: i32, t: i32, r: i32, b: i32) -> Vec<u8> {
    wrec(0x0324, &cat(vec![h16(4), h16(l), h16(t), h16(r), h16(t), h16(r), h16(b), h16(l), h16(b)]))
}

/// A 384 x 330 anisotropic picture (the Origin chart shape) holding one figure.
fn pic(fig: Vec<u8>) -> (f32, f32, f32, f32) {
    let recs = vec![map_mode(8), org(0, 0), ext(384, 330), fig];
    let p = parse(&placeable(&recs, [0, 0, 384, 330])).unwrap();
    extent(&p.items)
}

#[test]
fn rectangle_leaves_out_right_and_bottom() {
    let (got, want) = (pic(rect(258, 61, 264, 66)), pic(boxpoly(258, 61, 263, 65)));
    assert!(near(got, want), "rectangle {got:?}, want {want:?}");
}

#[test]
fn ellipse_leaves_out_right_and_bottom() {
    let (got, want) = (pic(ellipse(100, 40, 106, 45)), pic(boxpoly(100, 40, 105, 44)));
    assert!(near(got, want), "ellipse {got:?}, want {want:?}");
}

#[test]
fn reversed_bounds_shrink_toward_left_and_top() {
    let (got, want) = (pic(rect(264, 66, 258, 61)), pic(boxpoly(258, 61, 263, 65)));
    assert!(near(got, want), "reversed rectangle {got:?}, want {want:?}");
}

#[test]
fn one_unit_figures_are_kept() {
    // A 1-unit-wide rectangle keeps its width (never collapses); its 5-unit height still loses the bottom unit.
    let (got, want) = (pic(rect(10, 20, 11, 25)), pic(boxpoly(10, 20, 11, 24)));
    assert!(near(got, want), "thin rectangle {got:?}, want {want:?}");
}
