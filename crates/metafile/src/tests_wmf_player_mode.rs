//! Plain (non-placeable) WMF files play in the player's MM_ANISOTROPIC mode: a file that never sets its map
//! mode maps its signed window onto the picture, so a negative extent mirrors that axis ([MS-WMF] 2.1.1.16).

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

#[test]
fn negative_window_height_without_a_map_mode_flips_the_picture_upright() {
    // Clip art saved with the y axis pointing up: window origin at the top (y = 100), extent -100. The
    // rectangle covers logical y 50..100, the upper half in the file's own coordinates.
    let p = parse(&plain_wmf(&[org(0, 100), ext(200, -100), poly_box(0, 100, 200, 50)])).unwrap();
    assert_eq!((p.width, p.height), (200.0, 100.0));
    let e = extent(&p.items);
    assert!(near(e, (0.0, 0.0, 200.0, 50.0)), "drawn in the top half like PowerPoint: {e:?}");
}

#[test]
fn negative_window_width_without_a_map_mode_mirrors_the_picture() {
    let p = parse(&plain_wmf(&[org(200, 0), ext(-200, 100), poly_box(200, 0, 100, 100)])).unwrap();
    assert_eq!((p.width, p.height), (200.0, 100.0));
    let e = extent(&p.items);
    assert!(near(e, (0.0, 0.0, 100.0, 100.0)), "drawn in the left half: {e:?}");
}

#[test]
fn positive_window_without_a_map_mode_is_unchanged() {
    let p = parse(&plain_wmf(&[ext(200, 100), poly_box(0, 0, 200, 50)])).unwrap();
    assert_eq!((p.width, p.height), (200.0, 100.0));
    let e = extent(&p.items);
    assert!(near(e, (0.0, 0.0, 200.0, 50.0)), "{e:?}");
}

#[test]
fn explicit_mm_text_still_ignores_the_window_extent() {
    // SetMapMode(MM_TEXT): one logical unit per device unit, y down; the extent's sign does not apply.
    let p = parse(&plain_wmf(&[wrec(0x0103, &h16(1)), org(0, 100), ext(200, -100), poly_box(0, 100, 200, 50)])).unwrap();
    assert_eq!((p.width, p.height), (200.0, 100.0));
    let e = extent(&p.items);
    assert!(near(e, (0.0, 50.0, 200.0, 100.0)), "{e:?}");
}
