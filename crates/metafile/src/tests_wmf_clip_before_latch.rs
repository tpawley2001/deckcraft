//! A plain WMF that clips before the player viewport latches: the clip rectangle is in the window set
//! at that point, and the player's viewport is already in place ([MS-WMF] 2.1.1.16), so the clip lands
//! on the frame, not on a one-unit placeholder viewport that would hide the whole picture.

use crate::{Item, parse};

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

/// META_RECTANGLE (bottom, right, top, left).
fn rect(l: i32, t: i32, r: i32, b: i32) -> Vec<u8> {
    wrec(0x041B, &cat(vec![h16(b), h16(r), h16(t), h16(l)]))
}

/// META_SAVEDC.
fn save() -> Vec<u8> {
    wrec(0x001E, &[])
}

/// META_SCALEVIEWPORTEXT (yDenom, yNum, xDenom, xNum).
fn scale_viewport(x_num: i32, x_denom: i32, y_num: i32, y_denom: i32) -> Vec<u8> {
    wrec(0x0412, &cat(vec![h16(y_denom), h16(y_num), h16(x_denom), h16(x_num)]))
}

/// META_INTERSECTCLIPRECT (bottom, right, top, left).
fn clip(l: i32, t: i32, r: i32, b: i32) -> Vec<u8> {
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

fn near(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.5)
}

#[test]
fn clip_before_the_first_drawing_lands_on_the_frame() {
    let p = parse(&plain_wmf(&[org(0, 0), ext(1000, 500), clip(0, 0, 500, 250), rect(0, 0, 1000, 500)])).unwrap();
    assert_eq!((p.width, p.height), (1000.0, 500.0));
    let r = regions(&p.items);
    let Some(Some(region)) = r.first() else { panic!("a clipped rectangle: {r:?}") };
    assert_eq!(region.len(), 1, "{r:?}");
    assert!(near(region[0], [0.0, 0.0, 500.0, 250.0]), "{r:?}");
}

#[test]
fn clip_saved_before_a_viewport_scale_lands_on_the_frame() {
    let p =
        parse(&plain_wmf(&[org(0, 0), ext(1000, 500), save(), clip(100, 50, 900, 450), save(), scale_viewport(1, 2, 1, 2), rect(0, 0, 1000, 500)]))
            .unwrap();
    assert_eq!((p.width, p.height), (1000.0, 500.0));
    let r = regions(&p.items);
    let Some(Some(region)) = r.first() else { panic!("a clipped rectangle: {r:?}") };
    assert_eq!(region.len(), 1, "{r:?}");
    assert!(near(region[0], [100.0, 50.0, 900.0, 450.0]), "{r:?}");
}
