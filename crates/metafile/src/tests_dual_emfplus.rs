//! Dual EMF+ files (EMF+ header flag bit 0) play their EMF+ records and skip the plain EMF fallback,
//! except inside an EmfPlusGetDC window, as GDI+ (and so PowerPoint) does. MS-EMFPLUS 2.3.3.3, 2.3.10.

use crate::{Item, parse};

fn h32(v: u32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

fn e32(v: i32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

fn f32s(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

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

fn emf(records: &[Vec<u8>]) -> Vec<u8> {
    let body: Vec<u8> = records.concat();
    let eof = erec(14, &[0; 12]);
    let total = 88 + body.len() + eof.len();
    let mut h = vec![0u8; 88];
    h[0..4].copy_from_slice(&1u32.to_le_bytes());
    h[4..8].copy_from_slice(&88u32.to_le_bytes());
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

fn prec(typ: u16, flags: u16, data: &[u8]) -> Vec<u8> {
    let mut d = data.to_vec();
    while !d.len().is_multiple_of(4) {
        d.push(0);
    }
    let mut v = typ.to_le_bytes().to_vec();
    v.extend(flags.to_le_bytes());
    v.extend(((12 + d.len()) as u32).to_le_bytes());
    v.extend((d.len() as u32).to_le_bytes());
    v.extend(d);
    v
}

fn plus_comment(recs: &[Vec<u8>]) -> Vec<u8> {
    let body = recs.concat();
    let mut p = ((body.len() + 4) as u32).to_le_bytes().to_vec();
    p.extend(0x2B46_4D45u32.to_le_bytes());
    p.extend(body);
    erec(70, &p)
}

fn plus_header(dual: bool) -> Vec<u8> {
    prec(0x4001, u16::from(dual), &[h32(0xDBC0_1002), h32(0), h32(96), h32(96)].concat())
}

/// EmfPlusFillRects with an inline ARGB brush: one red rectangle.
fn red_fill() -> Vec<u8> {
    prec(0x400A, 0x8000, &[h32(0xFFFF_0000), h32(1), f32s(&[0.0, 0.0, 5.0, 5.0])].concat())
}

/// EMR_RECTANGLE (43) with the default (white) brush.
fn gdi_rect() -> Vec<u8> {
    erec(43, &[e32(0), e32(0), e32(9), e32(9)].concat())
}

fn get_dc() -> Vec<u8> {
    prec(0x4004, 0, &[])
}

fn fill_of(item: &Item) -> Option<[u8; 4]> {
    match item {
        Item::Path { fill, .. } => *fill,
        other => panic!("expected a path: {other:?}"),
    }
}

const RED: [u8; 4] = [255, 0, 0, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

#[test]
fn dual_file_draws_the_emfplus_fill_not_the_gdi_fallback() {
    let p = parse(&emf(&[plus_comment(&[plus_header(true), red_fill()]), gdi_rect()])).unwrap();
    assert_eq!(p.items.len(), 1, "{:?}", p.items);
    assert_eq!(fill_of(&p.items[0]), Some(RED));
}

#[test]
fn dual_file_with_only_a_header_skips_the_gdi_fallback() {
    let p = parse(&emf(&[plus_comment(&[plus_header(true)]), gdi_rect()])).unwrap();
    assert!(p.items.is_empty(), "{:?}", p.items);
}

#[test]
fn get_dc_opens_a_window_for_plain_records() {
    let p = parse(&emf(&[plus_comment(&[plus_header(true)]), plus_comment(&[get_dc()]), gdi_rect()])).unwrap();
    assert_eq!(p.items.len(), 1, "{:?}", p.items);
    assert_eq!(fill_of(&p.items[0]), Some(WHITE));
}

#[test]
fn an_emfplus_record_after_get_dc_closes_the_window() {
    let p = parse(&emf(&[plus_comment(&[plus_header(true), get_dc(), red_fill()]), gdi_rect()])).unwrap();
    assert_eq!(p.items.len(), 1, "{:?}", p.items);
    assert_eq!(fill_of(&p.items[0]), Some(RED));
}

#[test]
fn the_next_emfplus_comment_closes_the_window() {
    let p = parse(&emf(&[plus_comment(&[plus_header(true), get_dc()]), gdi_rect(), plus_comment(&[red_fill()]), gdi_rect()])).unwrap();
    let fills: Vec<_> = p.items.iter().map(fill_of).collect();
    assert_eq!(fills, vec![Some(WHITE), Some(RED)]);
}

#[test]
fn emfplus_only_and_plain_files_are_unchanged() {
    let only = parse(&emf(&[plus_comment(&[plus_header(false), red_fill()])])).unwrap();
    assert_eq!(only.items.iter().map(fill_of).collect::<Vec<_>>(), vec![Some(RED)]);
    let plain = parse(&emf(&[gdi_rect()])).unwrap();
    assert_eq!(plain.items.iter().map(fill_of).collect::<Vec<_>>(), vec![Some(WHITE)]);
}
