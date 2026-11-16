//! A WMF colour with high byte 0x01 is PALETTEINDEX(n): it takes entry n of the selected logical palette.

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

/// META_CREATEPALETTE: start 0x300, entries (r, g, b, flags 0).
fn palette(entries: &[[u8; 3]]) -> Vec<u8> {
    let mut p = 0x300u16.to_le_bytes().to_vec();
    p.extend((entries.len() as u16).to_le_bytes());
    for e in entries {
        p.extend([e[0], e[1], e[2], 0]);
    }
    wrec(0x00F7, &p)
}

fn select(i: u16) -> Vec<u8> {
    wrec(0x012D, &i.to_le_bytes())
}

fn select_palette(i: u16) -> Vec<u8> {
    wrec(0x0234, &i.to_le_bytes())
}

/// META_CREATEBRUSHINDIRECT, solid, raw COLORREF.
fn brush(c: u32) -> Vec<u8> {
    let mut p = 0u16.to_le_bytes().to_vec();
    p.extend(c.to_le_bytes());
    p.extend(0u16.to_le_bytes());
    wrec(0x02FC, &p)
}

/// META_CREATEPENINDIRECT, solid, width 1, raw COLORREF.
fn pen(c: u32) -> Vec<u8> {
    let mut p = 0u16.to_le_bytes().to_vec();
    p.extend(1i16.to_le_bytes());
    p.extend(0i16.to_le_bytes());
    p.extend(c.to_le_bytes());
    wrec(0x02FA, &p)
}

fn fills(items: &[Item]) -> Vec<Option<[u8; 4]>> {
    items.iter().filter_map(|i| if let Item::Path { fill, .. } = i { Some(*fill) } else { None }).collect()
}

fn strokes(items: &[Item]) -> Vec<Option<[u8; 3]>> {
    items.iter().filter_map(|i| if let Item::Path { stroke, .. } = i { Some(stroke.map(|(c, _)| [c[0], c[1], c[2]])) } else { None }).collect()
}

/// Palette: 0 black, 1 red, 2 (0x40,0x80,0xC0), ..., 19 white.
fn pal() -> Vec<u8> {
    let mut e = vec![[0u8, 0, 0]; 20];
    e[1] = [0xFF, 0, 0];
    e[2] = [0x40, 0x80, 0xC0];
    e[19] = [0xFF, 0xFF, 0xFF];
    palette(&e)
}

#[test]
fn palette_index_brush_and_pen_take_the_palette_entry() {
    // Object slots: 0 palette, 1 brush, 2 pen.
    let p = parse(&plain_wmf(&[
        org(0, 0),
        ext(1000, 500),
        pal(),
        select_palette(0),
        wrec(0x0035, &[]),
        brush(0x0100_0013),
        select(1),
        pen(0x0100_0002),
        select(2),
        rect(0, 0, 1000, 500),
    ]))
    .unwrap();
    assert_eq!(fills(&p.items), vec![Some([0xFF, 0xFF, 0xFF, 255])]);
    assert_eq!(strokes(&p.items), vec![Some([0x40, 0x80, 0xC0])]);
}

#[test]
fn palette_index_without_a_selected_palette_keeps_the_raw_bytes() {
    let p = parse(&plain_wmf(&[org(0, 0), ext(1000, 500), brush(0x0100_0013), select(0), rect(0, 0, 1000, 500)])).unwrap();
    assert_eq!(fills(&p.items), vec![Some([0x13, 0, 0, 255])]);
}

#[test]
fn palette_index_out_of_range_keeps_the_raw_bytes() {
    let p = parse(&plain_wmf(&[org(0, 0), ext(1000, 500), pal(), select_palette(0), brush(0x0100_0063), select(1), rect(0, 0, 1000, 500)])).unwrap();
    assert_eq!(fills(&p.items), vec![Some([0x63, 0, 0, 255])]);
}

#[test]
fn plain_rgb_colours_are_unchanged_with_a_palette_selected() {
    let p = parse(&plain_wmf(&[org(0, 0), ext(1000, 500), pal(), select_palette(0), brush(0x0013_0000), select(1), rect(0, 0, 1000, 500)])).unwrap();
    assert_eq!(fills(&p.items), vec![Some([0, 0, 0x13, 255])]);
}
