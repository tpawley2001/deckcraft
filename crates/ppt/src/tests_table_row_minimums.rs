//! Table row heights: a stored `tableRowProperties` height (0x03A0, [MS-ODRAW] 2.3.4.37) sets the
//! row's height, not the height between the cell rectangles' edges; PowerPoint draws the stored
//! height grown to the row's text. The deck is `super::streams_with_slide` around a slide built here.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{ShapeKind, Table};

use super::{MASTER_ID, anchor, drawing, fsp, le32, slide_atom, streams_with_slide, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};

const TABLE_PROPERTIES: u16 = 0x039F;
const TABLE_ROW_PROPERTIES: u16 = 0x03A0;
/// `OfficeArtFOPTEOPID.fComplex`.
const COMPLEX: u16 = 0x8000;

fn fopt_complex(entries: &[(u16, u32)], complex: &[u8]) -> Vec<u8> {
    let mut b = vec![];
    for (id, op) in entries {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&op.to_le_bytes());
    }
    b.extend_from_slice(complex);
    atom(rt::FOPT, entries.len() as u16, &b)
}

/// An `IMsoArray` ([MS-ODRAW] 2.2.51) of i32.
fn mso_array_i32(v: &[i32]) -> Vec<u8> {
    let n = v.len() as u16;
    let mut b = vec![];
    for x in [n, n, 4] {
        b.extend_from_slice(&x.to_le_bytes());
    }
    for x in v {
        b.extend_from_slice(&x.to_le_bytes());
    }
    b
}

fn cell(spid: u32, top: u32, bottom: u32, text: &str) -> Vec<u8> {
    container(rt::SP_CONTAINER, 0, &[fsp(1, spid, 0xA02), atom(rt::CHILD_ANCHOR, 0, &le32(&[800, top, 2400, bottom])), text_box(4, text, &[])])
}

/// One column, 200 pt wide at (100, 100) pt, with three cell rectangles 100 / 200 / 100 pt tall
/// (master units, 8 per point), and these stored row heights when given.
fn import(mins: Option<&[i32]>) -> deckcraft_model::Presentation {
    let data = mins.map(mso_array_i32).unwrap_or_default();
    let mut entries = vec![(TABLE_PROPERTIES, 1)];
    if mins.is_some() {
        entries.push((TABLE_ROW_PROPERTIES | COMPLEX, data.len() as u32));
    }
    let head = container(
        rt::SP_CONTAINER,
        0,
        &[atom(rt::FSPGR, 1, &le32(&[800, 800, 2400, 4000])), fsp(0, 2060, 0x201), fopt_complex(&entries, &data), anchor(800, 800, 2400, 4000)],
    );
    let group = container(rt::SPGR_CONTAINER, 0, &[head, cell(2061, 800, 1600, "A"), cell(2062, 1600, 3200, "B"), cell(2063, 3200, 4000, "C")]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[group])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn heights(p: &deckcraft_model::Presentation) -> Vec<f64> {
    let t: &Table = match &p.slides[0].shapes[0].kind {
        ShapeKind::Table(t) => t,
        other => panic!("expected a table, got {other:?}"),
    };
    assert_eq!(t.n_cols(), 1);
    t.rows.iter().map(|r| r.height).collect()
}

fn assert_heights(got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len(), "{got:?}");
    assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.01), "{got:?} != {want:?}");
}

/// The stored heights win over the cell rectangles, both smaller (row 1) and larger (row 2).
#[test]
fn stored_row_heights_win_over_the_cell_rectangles() {
    assert_heights(&heights(&import(Some(&[400, 520, 800]))), &[50.0, 65.0, 100.0]);
}

/// A stored height of 0 falls back to the grid row's height.
#[test]
fn a_zero_stored_row_height_takes_the_grid_height() {
    assert_heights(&heights(&import(Some(&[400, 0, 800]))), &[50.0, 200.0, 100.0]);
}

/// Without `tableRowProperties` the grid heights stand.
#[test]
fn without_stored_row_heights_the_grid_stands() {
    assert_heights(&heights(&import(None)), &[100.0, 200.0, 100.0]);
}
