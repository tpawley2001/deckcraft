//! The XOR / black mask / XOR idiom: shapes drawn with R2_XORPEN, a solid black shape drawn with
//! R2_COPYPEN, then the same shapes with R2_XORPEN again. Outside the black shape the two XOR passes
//! cancel; inside it 0 ^ A = A. GDI shows the XOR shapes clipped to the black shape and no black
//! ([MS-WMF] 2.1.1.7 BinaryRasterOperation). Old presentation and chart pictures draw gradient-filled
//! shapes this way.
//!
//! Three cases guard behaviour that must not change: a black shape without a second XOR run, a
//! coloured shape between the runs, and a lone XOR pair.

use crate::{Item, Seg, parse};

fn h16(v: i32) -> Vec<u8> {
    (v as i16).to_le_bytes().to_vec()
}

fn cat(parts: Vec<Vec<u8>>) -> Vec<u8> {
    parts.concat()
}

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

fn ext(w: i32, h: i32) -> Vec<u8> {
    wrec(0x020C, &cat(vec![h16(h), h16(w)]))
}

fn rop2(mode: i32) -> Vec<u8> {
    wrec(0x0104, &cat(vec![h16(mode), h16(0)]))
}

/// META_CREATEBRUSHINDIRECT, solid, `rgb` as 0xRRGGBB.
fn solid_brush(rgb: u32) -> Vec<u8> {
    let colorref = ((rgb & 0xFF) << 16) | (rgb & 0xFF00) | ((rgb >> 16) & 0xFF);
    wrec(0x02FC, &cat(vec![h16(0), colorref.to_le_bytes().to_vec(), h16(0)]))
}

/// META_CREATEPENINDIRECT with PS_NULL.
fn null_pen() -> Vec<u8> {
    wrec(0x02FA, &cat(vec![h16(5), h16(0), h16(0), 0u32.to_le_bytes().to_vec()]))
}

fn select(i: i32) -> Vec<u8> {
    wrec(0x012D, &h16(i))
}

fn delete(i: i32) -> Vec<u8> {
    wrec(0x01F0, &h16(i))
}

fn boxpoly(l: i32, t: i32, r: i32, b: i32) -> Vec<u8> {
    wrec(0x0324, &cat(vec![h16(4), h16(l), h16(t), h16(r), h16(t), h16(r), h16(b), h16(l), h16(b)]))
}

/// A box filled with a fresh solid brush (object slot 1; slot 0 holds the null pen).
fn filled(rgb: u32, l: i32, t: i32, r: i32, b: i32) -> Vec<Vec<u8>> {
    vec![solid_brush(rgb), select(1), boxpoly(l, t, r, b), delete(1)]
}

fn picture(body: Vec<Vec<Vec<u8>>>) -> Vec<Item> {
    let mut recs = vec![ext(100, 100), null_pen(), select(0)];
    recs.extend(body.into_iter().flatten());
    parse(&plain_wmf(&recs)).expect("parses").items
}

fn fills(items: &[Item]) -> Vec<[u8; 4]> {
    items.iter().filter_map(|i| if let Item::Path { fill: Some(c), .. } = i { Some(*c) } else { None }).collect()
}

const RED: u32 = 0xFF0000;

#[test]
fn black_mask_without_second_xor_run_is_drawn_as_before() {
    let items = picture(vec![vec![rop2(7)], filled(RED, 0, 0, 100, 100), vec![rop2(13)], filled(0, 25, 25, 75, 75)]);
    assert_eq!(fills(&items), vec![[0, 0, 0, 255]], "{items:?}");
}

#[test]
fn coloured_mask_between_xor_runs_is_drawn_as_before() {
    let items = picture(vec![
        vec![rop2(7)],
        filled(RED, 0, 0, 100, 100),
        vec![rop2(13)],
        filled(0x00FF00, 25, 25, 75, 75),
        vec![rop2(7)],
        filled(RED, 0, 0, 100, 100),
    ]);
    assert_eq!(fills(&items), vec![[0, 255, 0, 255]], "{items:?}");
}

#[test]
fn xor_pair_without_mask_draws_nothing() {
    let items = picture(vec![vec![rop2(7)], filled(RED, 0, 0, 100, 100), filled(RED, 0, 0, 100, 100)]);
    assert!(items.is_empty(), "{items:?}");
}

/// META_ELLIPSE in the box `l, t, r, b` (parameters are stored bottom first).
fn ellipse(l: i32, t: i32, r: i32, b: i32) -> Vec<u8> {
    wrec(0x0418, &cat(vec![h16(b), h16(r), h16(t), h16(l)]))
}

/// Bounds `[x0, y0, x1, y1]` of the segment end and control points.
fn bounds(segs: &[Seg]) -> [f32; 4] {
    let mut b = [f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY];
    let mut grow = |x: f32, y: f32| b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    for s in segs {
        match *s {
            Seg::Move(x, y) | Seg::Line(x, y) => grow(x, y),
            Seg::Cubic(a, c, d, e, x, y) => {
                grow(a, c);
                grow(d, e);
                grow(x, y);
            }
            Seg::Close => {}
        }
    }
    b
}

fn near(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1.5)
}

/// Every fill colour in the picture, inside clip items too.
fn all_fills(items: &[Item]) -> Vec<[u8; 4]> {
    let mut out = fills(items);
    for i in items {
        if let Item::Clipped { items, .. } = i {
            out.extend(all_fills(items));
        }
    }
    out
}

#[test]
fn black_mask_between_xor_runs_clips_the_second_run() {
    let items = picture(vec![
        vec![rop2(7)],
        filled(RED, 0, 0, 100, 100),
        vec![rop2(13)],
        filled(0, 25, 25, 75, 75),
        vec![rop2(7)],
        filled(RED, 0, 0, 100, 100),
    ]);
    assert_eq!(items.len(), 1, "{items:?}");
    let Item::Clipped { clip, items: kids, .. } = &items[0] else { panic!("expected a clip item: {items:?}") };
    assert!(near(bounds(clip), [25.0, 25.0, 75.0, 75.0]), "{clip:?}");
    assert_eq!(kids.len(), 1, "{kids:?}");
    let Item::Path { segs, fill, .. } = &kids[0] else { panic!("expected a path: {kids:?}") };
    assert_eq!(*fill, Some([255, 0, 0, 255]));
    assert!(near(bounds(segs), [0.0, 0.0, 100.0, 100.0]), "{segs:?}");
    assert!(!all_fills(&items).contains(&[0, 0, 0, 255]), "{items:?}");
}

#[test]
fn gradient_bands_are_clipped_to_an_ellipse_mask() {
    let bands = || [filled(RED, 0, 0, 100, 50), filled(0x0000FF, 0, 50, 100, 100)].concat();
    let items =
        picture(vec![vec![rop2(7)], bands(), vec![rop2(13), solid_brush(0), select(1), ellipse(10, 10, 90, 90), delete(1)], vec![rop2(7)], bands()]);
    assert_eq!(items.len(), 1, "{items:?}");
    let Item::Clipped { clip, items: kids, .. } = &items[0] else { panic!("expected a clip item: {items:?}") };
    assert!(clip.iter().any(|s| matches!(s, Seg::Cubic(..))), "the clip is the ellipse's outline: {clip:?}");
    assert!(near(bounds(clip), [10.0, 10.0, 90.0, 90.0]), "{clip:?}");
    assert_eq!(fills(kids), vec![[255, 0, 0, 255], [0, 0, 255, 255]], "{kids:?}");
    assert!(!all_fills(&items).contains(&[0, 0, 0, 255]), "{items:?}");
}

#[test]
fn back_to_back_idioms_clip_each_run_to_its_own_mask() {
    let idiom = |l: i32, r: i32| {
        [vec![rop2(7)], filled(RED, l, 0, r, 100), vec![rop2(13)], filled(0, l + 10, 10, r - 10, 90), vec![rop2(7)], filled(RED, l, 0, r, 100)]
            .concat()
    };
    let items = picture(vec![idiom(0, 50), idiom(50, 100)]);
    assert_eq!(items.len(), 2, "{items:?}");
    let clips: Vec<[f32; 4]> = items.iter().filter_map(|i| if let Item::Clipped { clip, .. } = i { Some(bounds(clip)) } else { None }).collect();
    assert_eq!(clips.len(), 2, "{items:?}");
    assert!(near(clips[0], [10.0, 10.0, 40.0, 90.0]) && near(clips[1], [60.0, 10.0, 90.0, 90.0]), "{clips:?}");
    assert!(!all_fills(&items).contains(&[0, 0, 0, 255]), "{items:?}");
}
