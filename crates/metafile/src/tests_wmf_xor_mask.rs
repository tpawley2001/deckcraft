//! The XOR / black mask / XOR idiom: shapes drawn with R2_XORPEN, a solid black shape drawn with
//! R2_COPYPEN, then the same shapes with R2_XORPEN again. Outside the black shape the two XOR passes
//! cancel; inside it 0 ^ A = A. GDI shows the XOR shapes clipped to the black shape and no black
//! ([MS-WMF] 2.1.1.7 BinaryRasterOperation). Old presentation and chart pictures draw gradient-filled
//! shapes this way.
//!
//! Cases 3-5 guard behaviour that must not change. Cases 1, 2 (and the render-crate case 6) are the
//! new behaviour: write them against the clip item you add (see the task spec table).

use crate::{Item, parse};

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

#[test]
#[ignore = "worker: write table case 1 against the new clip item, then remove this ignore"]
fn black_mask_between_xor_runs_clips_the_second_run() {
    // XOR red 0,0-100,100; COPY black 25,25-75,75; XOR red 0,0-100,100
    // -> one clip item (clip bounds 25,25-75,75) holding one red fill 0,0-100,100; no black fill anywhere.
    // Stub: the worker writes the assertions.
}

#[test]
#[ignore = "worker: write table case 2 (two bands, ellipse mask), then remove this ignore"]
fn gradient_bands_are_clipped_to_an_ellipse_mask() {
    // Stub: the worker writes the assertions.
}
