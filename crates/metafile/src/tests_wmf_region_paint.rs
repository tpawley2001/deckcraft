//! META_PAINTREGION and META_FILLREGION fill the region made by META_CREATEREGION ([MS-WMF] 2.3.3.13,
//! 2.3.3.6, Region object 2.2.1.5): PAINTREGION with the selected brush, FILLREGION with the brush named by
//! its handle (without selecting it). Each scan span covers [left, right) x [top, bottom) in logical units.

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

fn map_mode(m: i32) -> Vec<u8> {
    wrec(0x0103, &h16(m))
}

fn org(x: i32, y: i32) -> Vec<u8> {
    wrec(0x020B, &cat(vec![h16(y), h16(x)]))
}

fn ext(w: i32, h: i32) -> Vec<u8> {
    wrec(0x020C, &cat(vec![h16(h), h16(w)]))
}

/// META_CREATEBRUSHINDIRECT: style, COLORREF (r, g, b, 0), hatch.
fn brush(style: i32, rgb: [u8; 3]) -> Vec<u8> {
    wrec(0x02FC, &cat(vec![h16(style), vec![rgb[0], rgb[1], rgb[2], 0], h16(0)]))
}

fn select(h: i32) -> Vec<u8> {
    wrec(0x012D, &h16(h))
}

/// META_POLYGON through the four corners of a box (polygons have no excluded edge).
fn boxpoly(l: i32, t: i32, r: i32, b: i32) -> Vec<u8> {
    wrec(0x0324, &cat(vec![h16(4), h16(l), h16(t), h16(r), h16(t), h16(r), h16(b), h16(l), h16(b)]))
}

/// META_CREATEREGION from scans: each scan is (top, bottom, [(left, right), ...]).
fn region(scans: &[(i32, i32, Vec<(i32, i32)>)]) -> Vec<u8> {
    let (mut l, mut t, mut r, mut b) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    let mut body = Vec::new();
    let mut max_scan = 0;
    for (top, bottom, spans) in scans {
        let count = (spans.len() * 2) as i32;
        max_scan = max_scan.max(count);
        body.extend(h16(count));
        body.extend(h16(*top));
        body.extend(h16(*bottom));
        for (sl, sr) in spans {
            body.extend(h16(*sl));
            body.extend(h16(*sr));
            l = l.min(*sl);
            r = r.max(*sr);
        }
        body.extend(h16(count));
        t = t.min(*top);
        b = b.max(*bottom);
    }
    let size = 22 + body.len() as i32;
    let head =
        cat(vec![h16(0), h16(6), 0x2F6u32.to_le_bytes().to_vec(), h16(size), h16(scans.len() as i32), h16(max_scan), h16(l), h16(t), h16(r), h16(b)]);
    wrec(0x06FF, &cat(vec![head, body]))
}

fn paint_region(h: i32) -> Vec<u8> {
    wrec(0x012B, &h16(h))
}

/// META_FILLREGION: region handle, brush handle.
fn fill_region(rgn: i32, br: i32) -> Vec<u8> {
    wrec(0x0228, &cat(vec![h16(rgn), h16(br)]))
}

const CREAM: [u8; 3] = [0xFF, 0xFB, 0xF0];
const GREY: [u8; 3] = [0xC0, 0xC0, 0xC0];

/// A 384 x 330 anisotropic picture (a chart-picture shape).
fn play(records: Vec<Vec<u8>>) -> Vec<Item> {
    let mut recs = vec![map_mode(8), org(0, 0), ext(384, 330)];
    recs.extend(records);
    parse(&placeable(&recs, [0, 0, 384, 330])).unwrap().items
}

/// Filled paths: (fill rgb, subpath bounds).
fn fills(items: &[Item]) -> Vec<([u8; 3], Vec<[f32; 4]>)> {
    items
        .iter()
        .filter_map(|it| match it {
            Item::Path { segs, fill: Some(c), .. } => Some(([c[0], c[1], c[2]], subpaths(segs))),
            _ => None,
        })
        .collect()
}

fn subpaths(segs: &[Seg]) -> Vec<[f32; 4]> {
    let mut out: Vec<Vec<(f32, f32)>> = Vec::new();
    for s in segs {
        match s {
            Seg::Move(x, y) => out.push(vec![(*x, *y)]),
            Seg::Line(x, y) | Seg::Cubic(_, _, _, _, x, y) => {
                if let Some(p) = out.last_mut() {
                    p.push((*x, *y));
                }
            }
            Seg::Close => {}
        }
    }
    out.iter()
        .map(|p| {
            let f = |g: fn(&(f32, f32)) -> f32, lo: bool| {
                p.iter().map(g).fold(if lo { f32::MAX } else { f32::MIN }, if lo { f32::min } else { f32::max })
            };
            [f(|q| q.0, true), f(|q| q.1, true), f(|q| q.0, false), f(|q| q.1, false)]
        })
        .collect()
}

fn near(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3)
}

fn inside(p: (f32, f32), r: [f32; 4]) -> bool {
    p.0 > r[0] && p.0 < r[2] && p.1 > r[1] && p.1 < r[3]
}

/// Where the logical box (l, t, r, b) lands in picture units, read off a polygon through its corners.
fn mapped(l: i32, t: i32, r: i32, b: i32) -> [f32; 4] {
    let f = fills(&play(vec![brush(0, GREY), select(0), boxpoly(l, t, r, b)]));
    f[0].1[0]
}

#[test]
fn paintregion_fills_a_one_span_region_with_the_selected_brush() {
    // Objects: 0 = cream brush (selected), 1 = region.
    let items = play(vec![brush(0, CREAM), select(0), region(&[(10, 200, vec![(20, 300)])]), paint_region(1)]);
    let f = fills(&items);
    assert_eq!(f.len(), 1, "one filled path: {items:?}");
    assert_eq!(f[0].0, CREAM, "selected brush colour");
    assert_eq!(f[0].1.len(), 1, "one span, one rectangle");
    let want = mapped(20, 10, 300, 200);
    assert!(near(f[0].1[0], want), "span {:?}, want {want:?} (no right/bottom exclusion)", f[0].1[0]);
    let (stroke, even_odd) = items
        .iter()
        .find_map(|i| match i {
            Item::Path { stroke, even_odd, .. } => Some((*stroke, *even_odd)),
            _ => None,
        })
        .expect("a path");
    assert!(stroke.is_none(), "region paints have no outline");
    assert!(!even_odd, "nonzero fill");
}

#[test]
fn paintregion_leaves_the_hole_of_a_frame_region_unpainted() {
    // A frame around a plot area: 3 scans, the middle one with two spans (the chart-background shape).
    let rgn = region(&[(0, 50, vec![(0, 384)]), (50, 280, vec![(0, 60), (330, 384)]), (280, 330, vec![(0, 384)])]);
    let items = play(vec![brush(0, CREAM), select(0), rgn, paint_region(1)]);
    let f = fills(&items);
    assert_eq!(f.len(), 1, "one filled path: {items:?}");
    assert_eq!(f[0].0, CREAM);
    let rects = &f[0].1;
    assert_eq!(rects.len(), 4, "one rectangle per span: {rects:?}");
    let hole = mapped(60, 50, 330, 280);
    let centre = ((hole[0] + hole[2]) / 2.0, (hole[1] + hole[3]) / 2.0);
    assert!(rects.iter().all(|r| !inside(centre, *r)), "hole centre {centre:?} painted: {rects:?}");
    let band = mapped(0, 0, 384, 50);
    let top = ((band[0] + band[2]) / 2.0, (band[1] + band[3]) / 2.0);
    assert!(rects.iter().any(|r| inside(top, *r)), "top band {top:?} not painted: {rects:?}");
}

#[test]
fn fillregion_uses_the_named_brush_and_keeps_the_selected_one() {
    // Objects: 0 = cream brush (selected), 1 = grey brush (not selected), 2 = region.
    let items =
        play(vec![brush(0, CREAM), select(0), brush(0, GREY), region(&[(10, 40, vec![(20, 100)])]), fill_region(2, 1), boxpoly(200, 200, 250, 250)]);
    let f = fills(&items);
    assert_eq!(f.len(), 2, "region fill then the polygon: {items:?}");
    assert_eq!(f[0].0, GREY, "FILLREGION paints with the brush at its handle");
    assert!(near(f[0].1[0], mapped(20, 10, 100, 40)), "span {:?}", f[0].1[0]);
    assert_eq!(f[1].0, CREAM, "FILLREGION must not select its brush");
}

#[test]
fn null_brush_and_bad_handles_draw_nothing() {
    // Objects: 0 = null brush (selected), 1 = region, 2 = solid brush.
    let items = play(vec![
        brush(1, CREAM),
        select(0),
        region(&[(10, 40, vec![(20, 100)])]),
        paint_region(1),
        brush(0, GREY),
        fill_region(2, 2), // handle 2 is a brush, not a region
        fill_region(9, 2), // empty slot
        paint_region(0),   // a brush handle
    ]);
    assert!(fills(&items).is_empty(), "nothing filled: {items:?}");
}

#[test]
fn region_handles_still_count_for_later_objects() {
    // Objects: 0 = region, 1 = cream brush. Selecting handle 1 must pick the brush.
    let items = play(vec![region(&[(10, 40, vec![(20, 100)])]), brush(0, CREAM), select(1), paint_region(0)]);
    let f = fills(&items);
    assert_eq!(f.len(), 1, "{items:?}");
    assert_eq!(f[0].0, CREAM);
}
