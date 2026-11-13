//! A plain WMF slide-master blend (Apache POI `missing_core_records.ppt`): the frame window is set first,
//! then inside two META_SAVEDC blocks (and a clip) the file switches to MM_ANISOTROPIC, scales the
//! (player's) viewport with META_SCALEVIEWPORTEXT ([MS-WMF] 2.3.5.17) and sets a new window, and draws
//! nested filled polygons. PowerPoint draws the whole blend; a point (wx, wy) drawn after the scale lands
//! in frame units at X = (wx - 1608) * 10653 / 5524, Y = (wy - 873) * 9029 / 4180.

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

/// META_SCALEVIEWPORTEXT (yDenom, yNum, xDenom, xNum).
fn scale_viewport(x_num: i32, x_denom: i32, y_num: i32, y_denom: i32) -> Vec<u8> {
    wrec(0x0412, &cat(vec![h16(y_denom), h16(y_num), h16(x_denom), h16(x_num)]))
}

/// META_INTERSECTCLIPRECT (bottom, right, top, left).
fn clip(l: i32, t: i32, r: i32, b: i32) -> Vec<u8> {
    wrec(0x0416, &cat(vec![h16(b), h16(r), h16(t), h16(l)]))
}

/// META_CREATEPENINDIRECT: solid, width 0, black.
fn pen() -> Vec<u8> {
    wrec(0x02FA, &cat(vec![h16(0), h16(0), h16(0), vec![0, 0, 0, 0]]))
}

/// META_CREATEBRUSHINDIRECT: `style` (0 solid, 1 null) and colour.
fn brush(style: i32, rgb: [u8; 3]) -> Vec<u8> {
    wrec(0x02FC, &cat(vec![h16(style), vec![rgb[0], rgb[1], rgb[2], 0], h16(0)]))
}

/// META_SELECTOBJECT.
fn select(i: i32) -> Vec<u8> {
    wrec(0x012D, &h16(i))
}

/// META_DELETEOBJECT.
fn delete(i: i32) -> Vec<u8> {
    wrec(0x01F0, &h16(i))
}

/// META_POLYGON: the four corners of the box (x0, y0)-(x1, y1).
fn polygon(x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<u8> {
    let pts = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
    let mut p = h16(4);
    for (x, y) in pts {
        p.extend(h16(x));
        p.extend(h16(y));
    }
    wrec(0x0324, &p)
}

/// META_SETROP2.
fn rop2(m: i32) -> Vec<u8> {
    wrec(0x0104, &h16(m))
}

const OUTER: [u8; 3] = [23, 23, 94];
const CENTRE: [u8; 3] = [50, 50, 203];

fn blend() -> Vec<u8> {
    plain_wmf(&[
        org(0, 0),
        ext(6488, 4328),
        pen(),
        select(0),
        brush(1, [0, 0, 0]),
        select(1),
        rop2(13),
        save(),
        clip(0, 0, 6480, 4320),
        save(),
        map_mode(8),
        scale_viewport(10653, 6488, 9029, 4328),
        org(1608, 873),
        ext(5524, 4180),
        brush(0, OUTER),
        select(2),
        polygon(528, 96, 6000, 4224),
        select(1),
        delete(2),
        brush(0, CENTRE),
        select(2),
        polygon(3220, 2126, 3305, 2191),
        select(1),
        delete(2),
        restore(-1),
        restore(1),
    ])
}

/// (x0, y0, x1, y1, fill) of each filled path.
fn filled(items: &[Item]) -> Vec<(f32, f32, f32, f32, [u8; 4])> {
    items
        .iter()
        .filter_map(|i| match i {
            Item::Path { segs, fill: Some(fill), .. } => {
                let pts: Vec<(f32, f32)> = segs
                    .iter()
                    .filter_map(|s| match s {
                        Seg::Move(x, y) | Seg::Line(x, y) => Some((*x, *y)),
                        _ => None,
                    })
                    .collect();
                let lo = |f: fn(&(f32, f32)) -> f32| pts.iter().map(f).fold(f32::MAX, f32::min);
                let hi = |f: fn(&(f32, f32)) -> f32| pts.iter().map(f).fold(f32::MIN, f32::max);
                Some((lo(|p| p.0), lo(|p| p.1), hi(|p| p.0), hi(|p| p.1), *fill))
            }
            _ => None,
        })
        .collect()
}

fn within(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32), tol: f32) -> bool {
    [(a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3)].iter().all(|(x, y)| (x - y).abs() <= tol)
}

#[test]
fn blend_rings_draw_in_the_scaled_window() {
    let p = parse(&blend()).unwrap();
    assert_eq!((p.width, p.height), (6488.0, 4328.0), "the frame is the window set before the blocks");
    let f = filled(&p.items);
    assert_eq!(f.len(), 2, "both rings draw: {f:?}");
    let (o, c) = (f[0], f[1]);
    assert_eq!(&o.4[..3], &OUTER, "outer ring colour: {o:?}");
    assert_eq!(&c.4[..3], &CENTRE, "centre ring colour: {c:?}");
    // X = (wx - 1608) * 10653 / 5524, Y = (wy - 873) * 9029 / 4180 (computed, not measured).
    assert!(within((o.0, o.1, o.2, o.3), (-2082.8, -1678.4, 8469.9, 7238.3), 2.0), "outer ring: {o:?}");
    assert!(within((c.0, c.1, c.2, c.3), (3108.7, 2706.5, 3272.6, 2846.9), 2.0), "centre ring: {c:?}");
}
