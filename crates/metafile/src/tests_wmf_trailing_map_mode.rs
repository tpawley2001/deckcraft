//! Mapping records that play after the last drawing record do not move or scale anything already drawn:
//! a placeable WMF that ends with META_SETMAPMODE(MM_TEXT) still fills its frame (measured on PowerPoint,
//! Corel Presentations OLE previews; [MS-WMF] 2.3.5.17).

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

/// The Corel shape: two anisotropic windows (the second one equal to the bbox), drawing, then MM_TEXT.
fn corel(trailing: bool) -> Vec<u8> {
    let mut recs = vec![map_mode(8), org(0, 0), ext(25400, 19050), map_mode(8), org(0, 0), ext(1201, 901), poly_box(0, 0, 1201, 901)];
    if trailing {
        recs.push(map_mode(1));
    }
    placeable(&recs, [0, 0, 1201, 901])
}

#[test]
fn trailing_mm_text_keeps_the_frame() {
    let p = parse(&corel(true)).unwrap();
    let e = extent(&p.items);
    assert!(near(e, (0.0, 0.0, p.width, p.height)), "the bbox-sized rectangle fills the picture {}x{}: {e:?}", p.width, p.height);
}

#[test]
fn trailing_mm_text_draws_like_without_it() {
    let (a, b) = (parse(&corel(true)).unwrap(), parse(&corel(false)).unwrap());
    assert_eq!((a.width, a.height), (b.width, b.height));
    assert!(near(extent(&a.items), extent(&b.items)), "{:?} vs {:?}", extent(&a.items), extent(&b.items));
}

#[test]
fn trailing_window_ext_keeps_the_frame() {
    // Any mapping record after the last drawing is ignored for placement, not just SETMAPMODE.
    let recs = vec![map_mode(8), org(0, 0), ext(1201, 901), poly_box(0, 0, 1201, 901), ext(25400, 19050)];
    let p = parse(&placeable(&recs, [0, 0, 1201, 901])).unwrap();
    let e = extent(&p.items);
    assert!(near(e, (0.0, 0.0, p.width, p.height)), "{}x{}: {e:?}", p.width, p.height);
}
