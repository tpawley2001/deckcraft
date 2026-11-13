//! RecolorInfoAtom (record 0x0FE7, in a shape's client data): PowerPoint 97-2003's Recolor Picture.
//! Layout read from real PowerPoint 2003 files: 12-byte header (flags, cColors, cFills, 6 unused), then
//! 44-byte entries (u16 flags bit 0 = recolour; `to` r,g,b as u16 high bytes at 2; `from` at 12).
//! PowerPoint's PDF export draws an Equation Editor WMF recoloured black -> (255, 51, 0) exactly #FF3300.
//! Colour entries recolour pens, brushes and text; fill entries brushes only (unverified: most likely).
#![allow(clippy::unwrap_used)]

use crate::recolor_info::{RecolorEntry, RecolorInfo, recolor_emf, recolor_wmf};

fn wide(rgb: [u8; 3]) -> Vec<u8> {
    rgb.iter().flat_map(|c| [0u8, *c]).collect()
}

fn entry(apply: bool, from: [u8; 3], to: [u8; 3], unknown: u8) -> Vec<u8> {
    let mut e = vec![u8::from(apply), 0];
    e.extend(wide(to));
    e.extend([unknown, 0, 0, 0]);
    e.extend(wide(from));
    e.resize(44, 0);
    e
}

fn atom_body(colors: &[Vec<u8>], fills: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![1, 0];
    b.extend((colors.len() as u16).to_le_bytes());
    b.extend((fills.len() as u16).to_le_bytes());
    b.extend([0u8; 6]);
    for e in colors.iter().chain(fills) {
        b.extend(e);
    }
    b
}

const BLACK: [u8; 3] = [0, 0, 0];
const WHITE: [u8; 3] = [255, 255, 255];
const ORANGE: [u8; 3] = [255, 51, 0];
const BLUE: [u8; 3] = [0, 0, 255];

/// The bytes of a real equation's atom: black -> #FF3300, white listed but unchanged.
fn equation_atom() -> Vec<u8> {
    atom_body(&[entry(true, BLACK, ORANGE, 8), entry(false, WHITE, WHITE, 8)], &[])
}

fn info(colors: &[(bool, [u8; 3], [u8; 3])], fills: &[(bool, [u8; 3], [u8; 3])]) -> RecolorInfo {
    let e = |v: &[(bool, [u8; 3], [u8; 3])]| v.iter().map(|&(apply, from, to)| RecolorEntry { apply, from, to }).collect();
    RecolorInfo { colors: e(colors), fills: e(fills) }
}

#[test]
fn parses_the_equation_atom() {
    let got = RecolorInfo::parse(&equation_atom()).expect("parsed");
    assert_eq!(got, info(&[(true, BLACK, ORANGE), (false, WHITE, WHITE)], &[]));
}

#[test]
fn parses_fill_entries_after_colour_entries() {
    let body = atom_body(&[entry(true, BLACK, ORANGE, 5)], &[entry(true, WHITE, BLUE, 8)]);
    let got = RecolorInfo::parse(&body).expect("parsed");
    assert_eq!(got, info(&[(true, BLACK, ORANGE)], &[(true, WHITE, BLUE)]));
}

#[test]
fn truncated_atom_is_ignored() {
    let mut body = equation_atom();
    body.truncate(12 + 44 + 10);
    assert_eq!(RecolorInfo::parse(&body), None);
    assert_eq!(RecolorInfo::parse(&[1, 0]), None);
}

// ---- WMF ----

fn colorref(rgb: [u8; 3]) -> [u8; 4] {
    [rgb[0], rgb[1], rgb[2], 0]
}

fn rec(func: u16, params: &[u8]) -> Vec<u8> {
    let words = 3 + params.len() / 2;
    let mut r = (words as u32).to_le_bytes().to_vec();
    r.extend(func.to_le_bytes());
    r.extend(params);
    r
}

fn set_text_color(rgb: [u8; 3]) -> Vec<u8> {
    rec(0x0209, &colorref(rgb))
}

fn create_pen(rgb: [u8; 3]) -> Vec<u8> {
    // style PS_SOLID, width (15, 0), colour.
    let mut p = vec![0, 0, 15, 0, 0, 0];
    p.extend(colorref(rgb));
    rec(0x02FA, &p)
}

fn create_brush(rgb: [u8; 3]) -> Vec<u8> {
    // style BS_SOLID, colour, hatch 0.
    let mut p = vec![0, 0];
    p.extend(colorref(rgb));
    p.extend([0, 0]);
    rec(0x02FC, &p)
}

/// META_HEADER + records + META_EOF; with the 22-byte placeable header when `placeable`.
fn wmf(records: &[Vec<u8>], placeable: bool) -> Vec<u8> {
    let body: Vec<u8> = records.iter().flatten().copied().chain(rec(0, &[])).collect();
    let total_words = (18 + body.len()) / 2;
    let mut h = vec![1, 0, 9, 0, 0, 3];
    h.extend((total_words as u32).to_le_bytes());
    h.extend(4u16.to_le_bytes());
    h.extend(8u32.to_le_bytes());
    h.extend(0u16.to_le_bytes());
    let mut out = vec![];
    if placeable {
        out.extend(0x9AC6_CDD7u32.to_le_bytes());
        out.extend([0u8; 2]); // hwmf
        out.extend([0, 0, 0, 0, 0xE8, 0x03, 0xE8, 0x03]); // bbox 0,0,1000,1000
        out.extend(1440u16.to_le_bytes());
        out.extend([0u8; 4]); // reserved
        out.extend([0u8; 2]); // checksum (not checked)
    }
    out.extend(h);
    out.extend(body);
    out
}

#[test]
fn equation_wmf_turns_black_ink_orange() {
    for placeable in [false, true] {
        let src = wmf(&[set_text_color(BLACK), create_pen(BLACK), create_brush(BLACK), create_brush(WHITE), create_pen(BLUE)], placeable);
        let want = wmf(&[set_text_color(ORANGE), create_pen(ORANGE), create_brush(ORANGE), create_brush(WHITE), create_pen(BLUE)], placeable);
        let info = RecolorInfo::parse(&equation_atom()).expect("parsed");
        let got = recolor_wmf(&src, &info).expect("recoloured");
        assert_eq!(got, want, "placeable={placeable}");
    }
}

#[test]
fn entries_without_the_recolour_bit_change_nothing() {
    let src = wmf(&[set_text_color(BLACK), create_pen(BLACK)], true);
    assert_eq!(recolor_wmf(&src, &info(&[(false, BLACK, ORANGE)], &[])), None);
    // Nothing matches `from`: unchanged too.
    assert_eq!(recolor_wmf(&src, &info(&[(true, BLUE, ORANGE)], &[])), None);
}

#[test]
fn fill_entries_recolour_brushes_only() {
    let src = wmf(&[set_text_color(WHITE), create_pen(WHITE), create_brush(WHITE)], true);
    let want = wmf(&[set_text_color(WHITE), create_pen(WHITE), create_brush(BLUE)], true);
    assert_eq!(recolor_wmf(&src, &info(&[], &[(true, WHITE, BLUE)])), Some(want));
}

// ---- EMF ----

fn emr(kind: u32, params: &[u8]) -> Vec<u8> {
    let mut r = kind.to_le_bytes().to_vec();
    r.extend(((8 + params.len()) as u32).to_le_bytes());
    r.extend(params);
    r
}

/// A minimal EMF: EMR_HEADER (88 bytes), records, EMR_EOF.
fn emf(records: &[Vec<u8>]) -> Vec<u8> {
    let mut header = vec![0u8; 80];
    header[32..36].copy_from_slice(&0x464D_4520u32.to_le_bytes()); // " EMF"
    header[36..40].copy_from_slice(&0x0001_0000u32.to_le_bytes());
    let mut out = emr(1, &header);
    for r in records {
        out.extend(r);
    }
    out.extend(emr(14, &[0u8; 12]));
    out
}

fn emr_text_color(rgb: [u8; 3]) -> Vec<u8> {
    emr(24, &colorref(rgb))
}

fn emr_create_pen(rgb: [u8; 3]) -> Vec<u8> {
    // ihPen 1, LogPen: style 0, width (15, 0), colour.
    let mut p = 1u32.to_le_bytes().to_vec();
    p.extend([0u8; 4]);
    p.extend([15, 0, 0, 0, 0, 0, 0, 0]);
    p.extend(colorref(rgb));
    emr(38, &p)
}

fn emr_create_brush(rgb: [u8; 3]) -> Vec<u8> {
    // ihBrush 2, LogBrush: style 0, colour, hatch 0.
    let mut p = 2u32.to_le_bytes().to_vec();
    p.extend([0u8; 4]);
    p.extend(colorref(rgb));
    p.extend([0u8; 4]);
    emr(39, &p)
}

#[test]
fn equation_emf_turns_black_ink_orange() {
    let src = emf(&[emr_text_color(BLACK), emr_create_pen(BLACK), emr_create_brush(BLACK), emr_create_brush(WHITE)]);
    let want = emf(&[emr_text_color(ORANGE), emr_create_pen(ORANGE), emr_create_brush(ORANGE), emr_create_brush(WHITE)]);
    let info = RecolorInfo::parse(&equation_atom()).expect("parsed");
    assert_eq!(recolor_emf(&src, &info), Some(want));
}
