//! A plain WMF's player viewport latches when the first record that draws plays: state records (SETROP2,
//! SETPOLYFILLMODE, SETBKMODE, object creation and selection) between a placeholder window and the real one do
//! not latch it. Mapping records after the last drawing record do not change the frame. Both shapes come from
//! OLE chart previews in old .ppt decks that PowerPoint draws filling their frame ([MS-WMF] 2.3).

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

/// META_SETROP2 (mode, reserved).
fn rop2(m: i32) -> Vec<u8> {
    wrec(0x0104, &cat(vec![h16(m), h16(0)]))
}

/// META_SETPOLYFILLMODE (mode, reserved).
fn polyfill(m: i32) -> Vec<u8> {
    wrec(0x0106, &cat(vec![h16(m), h16(0)]))
}

/// META_SETBKMODE (mode, reserved).
fn bk_mode(m: i32) -> Vec<u8> {
    wrec(0x0102, &cat(vec![h16(m), h16(0)]))
}

/// META_SETTEXTCOLOR (COLORREF).
fn text_color(c: u32) -> Vec<u8> {
    wrec(0x0209, &c.to_le_bytes())
}

/// META_SETVIEWPORTORG (y, x).
fn vp_org(x: i32, y: i32) -> Vec<u8> {
    wrec(0x020D, &cat(vec![h16(y), h16(x)]))
}

/// META_SETVIEWPORTEXT (height, width).
fn vp_ext(w: i32, h: i32) -> Vec<u8> {
    wrec(0x020E, &cat(vec![h16(h), h16(w)]))
}

/// The first path's bounds as fractions of the picture size.
fn relative(p: &crate::Picture) -> (f32, f32, f32, f32) {
    let e = extent(&p.items);
    (e.0 / p.width, e.1 / p.height, e.2 / p.width, e.3 / p.height)
}

fn near_rel(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    [(a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3)].iter().all(|(x, y)| (x - y).abs() < 0.01)
}

/// File A in miniature: a placeholder window, two state records, then the real window and the drawing.
fn file_a(state_between: bool) -> Vec<u8> {
    let mut r = vec![map_mode(8), org(0, 0), ext(25612, 20029)];
    if state_between {
        r.extend([rop2(13), polyfill(1)]);
    }
    r.extend([map_mode(8), org(0, 0), ext(969, 758), poly_box(100, 100, 869, 658)]);
    plain_wmf(&r)
}

#[test]
fn state_records_before_the_real_window_do_not_latch_the_viewport() {
    // PowerPoint draws the drawing in the 969 x 758 window filling the frame.
    let p = parse(&file_a(true)).unwrap();
    assert_eq!((p.width, p.height), (969.0, 758.0));
    let e = extent(&p.items);
    assert!(near(e, (100.0, 100.0, 869.0, 658.0)), "{e:?}");
}

#[test]
fn guard_placeholder_window_without_state_records_already_works() {
    let p = parse(&file_a(false)).unwrap();
    assert_eq!((p.width, p.height), (969.0, 758.0));
    let e = extent(&p.items);
    assert!(near(e, (100.0, 100.0, 869.0, 658.0)), "{e:?}");
}

/// File B in miniature: placeholder windows, a viewport set by the file, state records, the real window, a
/// rectangle covering it, and (optionally) junk mapping records after the drawing.
fn file_b(tail: bool) -> Vec<u8> {
    let mut r = vec![
        map_mode(8),
        org(0, 0),
        ext(11800, 5398),
        map_mode(8),
        org(0, 0),
        ext(447, 205),
        vp_org(-6, -4),
        vp_ext(447, 204),
        bk_mode(2),
        text_color(0),
        org(0, 0),
        ext(648, 296),
        poly_box(0, 0, 648, 296),
        poly_box(100, 50, 300, 150),
        bk_mode(1),
    ];
    if tail {
        r.extend([org(-30749, 0), ext(-30749, -3512), vp_org(1, 27521), vp_ext(19720, -3464), map_mode(1), map_mode(1)]);
    }
    plain_wmf(&r)
}

#[test]
fn mapping_records_after_the_last_drawing_do_not_move_the_frame() {
    // PowerPoint draws the 648 x 296 rectangle as the whole picture.
    let p = parse(&file_b(true)).unwrap();
    let r = relative(&p);
    assert!(near_rel(r, (0.0, 0.0, 1.0, 1.0)), "{r:?} in {}x{}", p.width, p.height);
}

#[test]
fn guard_same_file_without_the_trailing_mapping() {
    let p = parse(&file_b(false)).unwrap();
    let r = relative(&p);
    assert!(near_rel(r, (0.0, 0.0, 1.0, 1.0)), "{r:?} in {}x{}", p.width, p.height);
}

#[test]
fn trailing_records_keep_the_frame_and_the_inner_drawing() {
    let a = parse(&file_b(false)).unwrap();
    let b = parse(&file_b(true)).unwrap();
    assert_eq!((a.width, a.height), (b.width, b.height));
    let second = |p: &crate::Picture| extent(&p.items[1..]);
    let (ea, eb) = (second(&a), second(&b));
    assert!(near(ea, eb), "{ea:?} vs {eb:?}");
}
