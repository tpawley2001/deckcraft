//! A plain WMF often brackets its drawing with META_SAVEDC ... META_RESTOREDC. The final restore pops the
//! window/viewport the drawing was played in; the picture frame is still that window, not the restored
//! default ([MS-WMF] 2.3.5.10, 2.3.5.11).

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

/// META_SAVEDC.
fn save() -> Vec<u8> {
    wrec(0x001E, &[])
}

/// META_RESTOREDC(n).
fn restore(n: i32) -> Vec<u8> {
    wrec(0x0127, &h16(n))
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

#[test]
fn restore_after_window() {
    // The shape of the SNS slide-master logo: centred window, drawing, RestoreDC(-1) at the end.
    let p = parse(&plain_wmf(&[save(), org(-4989, -570), ext(9978, 1140), poly_box(-4989, -570, 4989, 570), restore(-1)])).unwrap();
    assert_eq!((p.width, p.height), (9978.0, 1140.0));
    let e = extent(&p.items);
    assert!(near(e, (0.0, 0.0, 9978.0, 1140.0)), "{e:?}");
}

#[test]
fn restore_small() {
    let p = parse(&plain_wmf(&[save(), ext(200, 100), poly_box(0, 0, 100, 50), restore(-1)])).unwrap();
    assert_eq!((p.width, p.height), (200.0, 100.0));
    let e = extent(&p.items);
    assert!(near(e, (0.0, 0.0, 100.0, 50.0)), "{e:?}");
}

#[test]
fn restore_flipped() {
    let p = parse(&plain_wmf(&[save(), org(0, 100), ext(200, -100), poly_box(0, 100, 200, 50), restore(-1)])).unwrap();
    assert_eq!((p.width, p.height), (200.0, 100.0));
    let e = extent(&p.items);
    assert!(near(e, (0.0, 0.0, 200.0, 50.0)), "drawn in the top half: {e:?}");
}

#[test]
fn control_no_restore() {
    let p = parse(&plain_wmf(&[org(-4989, -570), ext(9978, 1140), poly_box(-4989, -570, 4989, 570)])).unwrap();
    assert_eq!((p.width, p.height), (9978.0, 1140.0));
    let e = extent(&p.items);
    assert!(near(e, (0.0, 0.0, 9978.0, 1140.0)), "{e:?}");
}

#[test]
fn control_placeable() {
    // 1440 units per inch: a 2880 x 1440 bbox is 144 x 72 pt whatever the DC stack does.
    let recs = [save(), org(0, 0), ext(2880, 1440), poly_box(0, 0, 1440, 720), restore(-1)];
    let p = parse(&placeable(&recs, [0, 0, 2880, 1440])).unwrap();
    assert_eq!((p.width, p.height), (144.0, 72.0));
    let e = extent(&p.items);
    assert!(near(e, (0.0, 0.0, 72.0, 36.0)), "{e:?}");
}
