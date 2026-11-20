//! A plain WMF (MS Graph / Excel charts in old decks) that sets only its window and draws every element in
//! its own META_SAVEDC ... META_RESTOREDC(-1) block. The player sets up the viewport before the file plays
//! ([MS-WMF] 2.1.1.16), so it is part of every saved state: a RestoreDC after the first drawing must not
//! drop it, and every block draws at the same scale (PowerPoint draws the whole chart).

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

/// The (x0, y0, x1, y1) bounds of each path item, in picture units.
fn extents(items: &[Item]) -> Vec<(f32, f32, f32, f32)> {
    items
        .iter()
        .filter_map(|i| match i {
            Item::Path { segs, .. } => Some(segs),
            _ => None,
        })
        .map(|segs| {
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
        })
        .collect()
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

/// META_SETMAPMODE.
fn map_mode(m: i32) -> Vec<u8> {
    wrec(0x0103, &h16(m))
}

/// META_SETVIEWPORTEXT (height, width).
fn vext(w: i32, h: i32) -> Vec<u8> {
    wrec(0x020E, &cat(vec![h16(h), h16(w)]))
}

#[test]
fn every_saved_block_draws_at_the_player_scale() {
    // The chart's shape: window set up front, empty blocks, then each element in its own block.
    let p = parse(&plain_wmf(&[
        map_mode(8),
        org(0, 0),
        ext(3000, 2000),
        save(),
        restore(-1),
        save(),
        poly_box(100, 100, 200, 200),
        restore(-1),
        save(),
        poly_box(2800, 1800, 2900, 1900),
        restore(-1),
        save(),
        poly_box(1000, 500, 2000, 1500),
        restore(-1),
    ]))
    .unwrap();
    assert_eq!((p.width, p.height), (3000.0, 2000.0));
    let e = extents(&p.items);
    assert_eq!(e.len(), 3, "{e:?}");
    assert!(near(e[0], (100.0, 100.0, 200.0, 200.0)), "first block: {:?}", e[0]);
    assert!(near(e[1], (2800.0, 1800.0, 2900.0, 1900.0)), "second block, after a RestoreDC: {:?}", e[1]);
    assert!(near(e[2], (1000.0, 500.0, 2000.0, 1500.0)), "third block: {:?}", e[2]);
}

#[test]
fn guard_a_single_block_is_unchanged() {
    let p = parse(&plain_wmf(&[map_mode(8), ext(3000, 2000), save(), poly_box(0, 0, 3000, 2000), restore(-1)])).unwrap();
    assert_eq!((p.width, p.height), (3000.0, 2000.0));
    assert!(near(extents(&p.items)[0], (0.0, 0.0, 3000.0, 2000.0)));
}

#[test]
fn guard_drawing_outside_any_block_is_unchanged() {
    let p = parse(&plain_wmf(&[map_mode(8), ext(3000, 2000), poly_box(100, 100, 200, 200), poly_box(2800, 1800, 2900, 1900)])).unwrap();
    let e = extents(&p.items);
    assert!(near(e[0], (100.0, 100.0, 200.0, 200.0)) && near(e[1], (2800.0, 1800.0, 2900.0, 1900.0)), "{e:?}");
}

#[test]
fn guard_the_files_own_viewport_is_not_overridden() {
    // The file sets its own viewport before drawing: no player latch happens, results as today.
    let own = parse(&plain_wmf(&[map_mode(8), ext(3000, 2000), vext(300, 200), save(), poly_box(100, 100, 200, 200), restore(-1)])).unwrap();
    let e = extents(&own.items);
    assert!(near(e[0], (10.0, 10.0, 20.0, 20.0)), "{e:?}");
}
