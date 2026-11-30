//! The see-through shadow written as R2_NOP shape, R2_MASKPEN checker pattern, one R2_XORPEN fill
//! ([MS-WMF] 2.1.1.7 BinaryRasterOperation). The pattern's black pixels take the colour of the XOR
//! fill that follows, never one left over from earlier drawing; without such a fill the pattern
//! draws as before.

use crate::{Item, Picture, Tile, parse};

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

fn picture(records: &[Vec<u8>]) -> Picture {
    let mut body = wrec(0x020C, &cat(vec![h16(100), h16(200)]));
    body.extend(records.concat());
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
    parse(&f).unwrap()
}

fn rop2(mode: i32) -> Vec<u8> {
    wrec(0x0104, &h16(mode))
}

/// META_CREATEBRUSHINDIRECT, solid, `colorref` as stored (0x00BBGGRR).
fn solid(colorref: u32) -> Vec<u8> {
    wrec(0x02FC, &cat(vec![h16(0), colorref.to_le_bytes().to_vec(), h16(0)]))
}

fn select(i: i32) -> Vec<u8> {
    wrec(0x012D, &h16(i))
}

fn delete(i: i32) -> Vec<u8> {
    wrec(0x01F0, &h16(i))
}

fn square(x: i32) -> Vec<u8> {
    wrec(0x0324, &cat(vec![h16(4), h16(x), h16(0), h16(x + 40), h16(0), h16(x + 40), h16(40), h16(x), h16(40)]))
}

/// META_DIBCREATEPATTERNBRUSH with an 8x8 white/black checker (rows 0x55 / 0xAA).
fn checker() -> Vec<u8> {
    let mut dib = cat(vec![40u32.to_le_bytes().to_vec(), 8i32.to_le_bytes().to_vec(), 8i32.to_le_bytes().to_vec(), h16(1), h16(1), vec![0; 24]]);
    dib.extend([255, 255, 255, 0, 0, 0, 0, 0]);
    for r in [0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55] {
        dib.extend([r, 0, 0, 0]);
    }
    wrec(0x0142, &cat(vec![h16(5), h16(0), dib]))
}

fn the_pattern(p: &Picture) -> &Tile {
    let pats: Vec<_> = p.items.iter().filter_map(|i| if let Item::Pattern { tile, .. } = i { Some(tile) } else { None }).collect();
    assert_eq!(pats.len(), 1, "one pattern fill: {:?}", p.items);
    pats[0]
}

fn px(t: &Tile, x: usize) -> [u8; 4] {
    t.rgba[x * 4..x * 4 + 4].try_into().unwrap()
}

#[test]
fn an_earlier_finished_xor_does_not_colour_the_pattern() {
    let recs = [
        // A red XOR pair, then a blue copy, objects freed so the shadow reuses slots 0 and 1.
        rop2(7),
        solid(0x0000_00FF),
        select(0),
        square(100),
        square(100),
        rop2(13),
        solid(0x00FF_0000),
        select(1),
        wrec(0x041B, &cat(vec![h16(90), h16(190), h16(60), h16(160)])),
        delete(0),
        delete(1),
        // The shadow: NOP polygon, AND checker, XOR grey.
        rop2(11),
        square(0),
        rop2(9),
        checker(),
        select(0),
        wrec(0x041B, &cat(vec![h16(40), h16(40), h16(0), h16(0)])),
        rop2(7),
        solid(0x0080_8080),
        select(1),
        square(0),
        rop2(13),
    ];
    let p = picture(&recs);
    let t = the_pattern(&p);
    assert_eq!(px(t, 0)[3], 0, "white keeps what is below");
    assert_eq!(px(t, 1), [128, 128, 128, 255], "the XOR fill's grey, not the earlier red");
}

#[test]
fn a_held_pattern_without_a_following_xor_draws_black() {
    let recs = [
        rop2(9),
        checker(),
        select(0),
        wrec(0x041B, &cat(vec![h16(40), h16(40), h16(0), h16(0)])),
        rop2(13),
        solid(0x0000_FF00),
        select(1),
        square(100),
    ];
    let p = picture(&recs);
    assert!(matches!(p.items.first(), Some(Item::Pattern { .. })), "the pattern stays below the later shape: {:?}", p.items);
    let t = the_pattern(&p);
    assert_eq!(px(t, 0)[3], 0);
    assert_eq!(px(t, 1), [0, 0, 0, 255]);
    assert!(p.items.iter().any(|i| matches!(i, Item::Path { fill: Some([0, 255, 0, 255]), .. })), "{:?}", p.items);
}
