//! PowerPoint draws a WMF picture past META_INTERSECTCLIPRECT (0x0416): records drawn after it are not
//! limited to its rectangle (measured on real decks: PowerPoint's PDF export of such pictures carries
//! no clip at all). EMF's EMR_INTERSECTCLIPRECT still clips.

use crate::{Item, parse};

fn h16(v: i32) -> Vec<u8> {
    (v as i16).to_le_bytes().to_vec()
}

fn e32(v: i32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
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

/// One EMF record: type, size, payload (padded to 4).
fn erec(typ: u32, payload: &[u8]) -> Vec<u8> {
    let mut p = payload.to_vec();
    while !p.len().is_multiple_of(4) {
        p.push(0);
    }
    let mut v = typ.to_le_bytes().to_vec();
    v.extend(((8 + p.len()) as u32).to_le_bytes());
    v.extend(p);
    v
}

/// An EMF file with an 88-byte header (bounds in device units, empty frame), the records and EOF.
fn emf(records: &[Vec<u8>], bounds: [i32; 4]) -> Vec<u8> {
    let body: Vec<u8> = records.concat();
    let eof = erec(14, &[0; 12]);
    let total = 88 + body.len() + eof.len();
    let mut h = vec![0u8; 88];
    h[0..4].copy_from_slice(&1u32.to_le_bytes());
    h[4..8].copy_from_slice(&88u32.to_le_bytes());
    h[8..24].copy_from_slice(&bounds.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>());
    h[40..44].copy_from_slice(&0x464D_4520u32.to_le_bytes());
    h[44..48].copy_from_slice(&0x0001_0000u32.to_le_bytes());
    h[48..52].copy_from_slice(&(total as u32).to_le_bytes());
    h[52..56].copy_from_slice(&((records.len() + 1) as u32).to_le_bytes());
    h[56..58].copy_from_slice(&1u16.to_le_bytes());
    h[72..76].copy_from_slice(&1000i32.to_le_bytes());
    h[76..80].copy_from_slice(&500i32.to_le_bytes());
    h[80..84].copy_from_slice(&250i32.to_le_bytes());
    h[84..88].copy_from_slice(&125i32.to_le_bytes());
    let mut out = h;
    out.extend(body);
    out.extend(eof);
    out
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

/// META_INTERSECTCLIPRECT (bottom, right, top, left).
fn intersect(l: i32, t: i32, r: i32, b: i32) -> Vec<u8> {
    wrec(0x0416, &cat(vec![h16(b), h16(r), h16(t), h16(l)]))
}

/// The clip region of each path.
fn regions(items: &[Item]) -> Vec<Option<Vec<[f32; 4]>>> {
    items
        .iter()
        .filter_map(|i| match i {
            Item::Path { region, .. } => Some(region.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn wmf_intersect_clip_rect_leaves_later_drawing_unclipped() {
    let p = parse(&plain_wmf(&[org(0, 0), ext(1000, 500), intersect(100, 50, 500, 250), rect(0, 0, 1000, 500)])).unwrap();
    assert_eq!((p.width, p.height), (1000.0, 500.0));
    assert_eq!(regions(&p.items), vec![None]);
}

#[test]
fn wmf_two_intersect_clip_rects_still_leave_drawing_unclipped() {
    // Two disjoint clips would leave nothing visible if applied; PowerPoint still draws the rectangle.
    let p = parse(&plain_wmf(&[org(0, 0), ext(1000, 500), intersect(0, 0, 100, 100), intersect(500, 300, 600, 400), rect(0, 0, 1000, 500)])).unwrap();
    assert_eq!(regions(&p.items), vec![None]);
}

#[test]
fn emf_intersect_clip_rect_still_clips() {
    let full = cat(vec![e32(0), e32(0), e32(80), e32(40)]);
    let clip = cat(vec![e32(10), e32(5), e32(40), e32(30)]);
    let p = parse(&emf(&[erec(43, &full), erec(30, &clip), erec(43, &full)], [0, 0, 80, 40])).unwrap();
    let r = regions(&p.items);
    assert_eq!(r.len(), 2, "{r:?}");
    assert_eq!(r[0], None);
    assert_eq!(r[1], Some(vec![[10.0, 5.0, 40.0, 30.0]]));
}
