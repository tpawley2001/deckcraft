//! A plain WMF's player viewport (its frame) is the window extent in effect when the first record other
//! than SETWINDOWEXT / SETWINDOWORG / SETMAPMODE plays, so a placeholder 1 x 1 extent written before the
//! real one does not shrink the picture to a single unit.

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

#[test]
fn placeholder_extent_before_the_real_one_is_ignored() {
    let p = parse(&plain_wmf(&[ext(1, 1), ext(200, 100), poly_box(0, 0, 100, 50)])).unwrap();
    assert_eq!((p.width, p.height), (200.0, 100.0));
    let e = extent(&p.items);
    assert!(near(e, (0.0, 0.0, 100.0, 50.0)), "{e:?}");
}

#[test]
fn repeated_placeholder_mapping_like_real_files() {
    let p = parse(&plain_wmf(&[
        map_mode(8),
        org(0, 0),
        ext(1, 1),
        map_mode(8),
        org(0, 0),
        ext(1, 1),
        ext(16000, 14049),
        org(0, 0),
        poly_box(0, 0, 8000, 14049),
    ]))
    .unwrap();
    assert_eq!((p.width, p.height), (16000.0, 14049.0));
    let e = extent(&p.items);
    assert!(near(e, (0.0, 0.0, 8000.0, 14049.0)), "{e:?}");
}

#[test]
fn window_change_after_drawing_started_keeps_the_first_viewport() {
    // Control: the viewport latches at the first drawing record; a later extent scales later drawing.
    let p = parse(&plain_wmf(&[ext(200, 100), poly_box(0, 0, 100, 50), ext(400, 200), poly_box(0, 0, 400, 200)])).unwrap();
    assert_eq!((p.width, p.height), (200.0, 100.0));
    let e = extent(&p.items);
    assert!(near(e, (0.0, 0.0, 100.0, 50.0)), "{e:?}");
}

#[test]
fn single_extent_is_unchanged() {
    // Control.
    let p = parse(&plain_wmf(&[org(0, 0), ext(300, 150), poly_box(0, 0, 150, 75)])).unwrap();
    assert_eq!((p.width, p.height), (300.0, 150.0));
    let e = extent(&p.items);
    assert!(near(e, (0.0, 0.0, 150.0, 75.0)), "{e:?}");
}

#[test]
fn window_only_file_keeps_its_last_extent() {
    // Control: no drawing record at all; the frame is the window, as today.
    let p = parse(&plain_wmf(&[ext(200, 100)]));
    if let Ok(p) = p {
        assert_eq!((p.width, p.height), (200.0, 100.0));
    }
}
