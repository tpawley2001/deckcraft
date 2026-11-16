//! Cosmetic pens with style PS_DOT (2) or PS_ALTERNATE (8) stroke a dotted hairline: `Item::Path::dotted`
//! is set so the renderer draws on/off dashes as long as the line width with butt ends. Solid, other
//! styles and geometric pens stay undotted. EMR_CREATEPEN [MS-EMF] 2.3.7.7, EMR_EXTCREATEPEN 2.3.7.9,
//! META_CREATEPENINDIRECT [MS-WMF] 2.3.4.5.

use crate::{Item, parse};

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

fn u(vals: &[u32]) -> Vec<u8> {
    vals.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn emf(records: &[Vec<u8>]) -> Vec<u8> {
    let body: Vec<u8> = records.concat();
    let eof = erec(14, &[0; 12]);
    let total = 88 + body.len() + eof.len();
    let mut h = vec![0u8; 88];
    h[0..4].copy_from_slice(&1u32.to_le_bytes());
    h[4..8].copy_from_slice(&88u32.to_le_bytes());
    h[8..24].copy_from_slice(&u(&[0, 0, 100, 100]));
    h[24..40].copy_from_slice(&u(&[0, 0, 2000, 2000]));
    h[40..44].copy_from_slice(&0x464D_4520u32.to_le_bytes());
    h[44..48].copy_from_slice(&0x0001_0000u32.to_le_bytes());
    h[48..52].copy_from_slice(&(total as u32).to_le_bytes());
    h[52..56].copy_from_slice(&((records.len() + 1) as u32).to_le_bytes());
    h[56..58].copy_from_slice(&1u16.to_le_bytes());
    h[72..88].copy_from_slice(&u(&[1000, 1000, 200, 200]));
    let mut out = h;
    out.extend(body);
    out.extend(eof);
    out
}

/// EMR_CREATEPEN slot 1 (style, width.x) then select it and draw a horizontal line 10,50 -> 90,50.
fn line_with_pen(pen: Vec<u8>) -> Vec<Item> {
    let recs = vec![
        pen,
        erec(37, &u(&[1])),      // EMR_SELECTOBJECT
        erec(27, &u(&[10, 50])), // EMR_MOVETOEX
        erec(54, &u(&[90, 50])), // EMR_LINETO
    ];
    parse(&emf(&recs)).expect("parses").items
}

fn create_pen(style: u32, width: u32) -> Vec<u8> {
    erec(38, &u(&[1, style, width, 0, 0x0000_0000]))
}

/// EMR_EXTCREATEPEN slot 1: offBmi, cbBmi, offBits, cbBits, then LogPenEx (style, width, BS_SOLID, colour, hatch, 0 entries).
fn ext_pen(style: u32, width: u32) -> Vec<u8> {
    erec(95, &u(&[1, 0, 0, 0, 0, style, width, 0, 0x0000_0000, 0, 0]))
}

fn dotted(items: &[Item]) -> Vec<bool> {
    items
        .iter()
        .filter_map(|it| match it {
            Item::Path { stroke: Some(_), dotted, .. } => Some(*dotted),
            _ => None,
        })
        .collect()
}

#[test]
fn cosmetic_ps_dot_pen_strokes_dotted() {
    assert_eq!(dotted(&line_with_pen(create_pen(2, 0))), vec![true], "PS_DOT width 0");
    assert_eq!(dotted(&line_with_pen(create_pen(2, 1))), vec![true], "PS_DOT width 1 is cosmetic too");
}

#[test]
fn ext_cosmetic_dot_and_alternate_strokes_dotted() {
    assert_eq!(dotted(&line_with_pen(ext_pen(0x0000_0002, 1))), vec![true], "PS_COSMETIC | PS_DOT");
    assert_eq!(dotted(&line_with_pen(ext_pen(0x0000_0008, 1))), vec![true], "PS_COSMETIC | PS_ALTERNATE");
}

#[test]
fn solid_other_styles_and_geometric_pens_stay_undotted() {
    assert_eq!(dotted(&line_with_pen(create_pen(0, 0))), vec![false], "PS_SOLID");
    assert_eq!(dotted(&line_with_pen(create_pen(1, 0))), vec![false], "PS_DASH is out of scope");
    assert_eq!(dotted(&line_with_pen(create_pen(2, 6))), vec![false], "a wide PS_DOT pen is not cosmetic");
    assert_eq!(dotted(&line_with_pen(ext_pen(0x0001_0002, 6))), vec![false], "PS_GEOMETRIC | PS_DOT");
}
