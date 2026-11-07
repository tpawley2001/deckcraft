//! Tables: an OfficeArt group whose `tableProperties` (0x039F, [MS-ODRAW] 2.3.4.36) has `fIsTable`
//! imports as a `ShapeKind::Table`. The deck is `super::streams_with_slide` around a slide built here.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{ColorRef, Fill, Rgba, ShapeKind, Table};

use super::{MASTER_ID, anchor, drawing, fsp, le32, slide_atom, streams_with_slide, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const TABLE_PROPERTIES: u16 = 0x039F;
const TABLE_ROW_PROPERTIES: u16 = 0x03A0;
/// `OfficeArtFOPTEOPID.fComplex`.
const COMPLEX: u16 = 0x8000;

/// An `OPT` record with complex data appended after the entries.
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

/// A child anchor: left, top, right, bottom in the group's units.
fn child_anchor(l: u32, t: u32, r: u32, b: u32) -> Vec<u8> {
    atom(rt::CHILD_ANCHOR, 0, &le32(&[l, t, r, b]))
}

fn cell(spid: u32, rect: [u32; 4], text: &str, fill: Option<u32>) -> Vec<u8> {
    let mut kids = vec![fsp(1, spid, 0xA02)];
    if let Some(rgb) = fill {
        kids.push(fopt_complex(&[(prop::FILL_COLOR, rgb)], &[]));
    }
    kids.push(child_anchor(rect[0], rect[1], rect[2], rect[3]));
    kids.push(text_box(4, text, &[]));
    container(rt::SP_CONTAINER, 0, &kids)
}

fn line(spid: u32, rect: [u32; 4], rgb: u32, emu: u32) -> Vec<u8> {
    container(
        rt::SP_CONTAINER,
        0,
        &[
            fsp(20, spid, 0xA02),
            fopt_complex(&[(prop::LINE_COLOR, rgb), (prop::LINE_WIDTH, emu)], &[]),
            child_anchor(rect[0], rect[1], rect[2], rect[3]),
        ],
    )
}

/// A 3 x 2 grid at (100, 100) pt, 400 x 200 pt, in master units (8 per point):
/// columns 800..1600..4000 (100, 300 pt), rows 800..1200..1600..2400 (50, 50, 100 pt).
/// | A       | B (red fill) |
/// | C (rows 1-2) | D       |
/// |  (covered)   | E       |
/// A blue 2 pt line runs along y = 1200 (under row 0).
fn table_group(flags: u32) -> Vec<u8> {
    let row_mins = mso_array_i32(&[400, 400, 400]);
    let group = container(
        rt::SP_CONTAINER,
        0,
        &[
            atom(rt::FSPGR, 1, &le32(&[800, 800, 4000, 2400])),
            fsp(0, 2060, 0x201),
            fopt_complex(&[(TABLE_PROPERTIES, flags), (TABLE_ROW_PROPERTIES | COMPLEX, row_mins.len() as u32)], &row_mins),
            anchor(800, 800, 4000, 2400),
        ],
    );
    container(
        rt::SPGR_CONTAINER,
        0,
        &[
            group,
            cell(2061, [800, 800, 1600, 1200], "A", None),
            cell(2062, [1600, 800, 4000, 1200], "B", Some(0x0000_00FF)),
            cell(2063, [800, 1200, 1600, 2400], "C", None),
            cell(2064, [1600, 1200, 4000, 1600], "D", None),
            cell(2065, [1600, 1600, 4000, 2400], "E", None),
            line(2066, [800, 1200, 4000, 1200], 0x00FF_0000, 25400),
        ],
    )
}

fn import(flags: u32) -> deckcraft_model::Presentation {
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[table_group(flags)])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn the_table(p: &deckcraft_model::Presentation) -> &Table {
    let shapes = &p.slides[0].shapes;
    assert_eq!(shapes.len(), 1);
    match &shapes[0].kind {
        ShapeKind::Table(t) => t,
        other => panic!("expected a table, got {other:?}"),
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

/// Guard: without `fIsTable` the group stays a group of its six children.
#[test]
fn a_group_without_the_table_flag_stays_a_group() {
    let p = import(0);
    match &p.slides[0].shapes[0].kind {
        ShapeKind::Group { children, .. } => assert_eq!(children.len(), 6),
        other => panic!("expected a group, got {other:?}"),
    }
}

#[test]
fn a_table_group_imports_as_a_table_with_its_grid() {
    let p = import(1);
    let sh = &p.slides[0].shapes[0];
    let x = sh.xfrm.unwrap();
    assert!(close(x.x, 100.0) && close(x.y, 100.0) && close(x.w, 400.0) && close(x.h, 200.0), "{x:?}");
    let t = the_table(&p);
    assert_eq!(t.cols.len(), 2);
    assert!(close(t.cols[0], 100.0) && close(t.cols[1], 300.0), "{:?}", t.cols);
    let heights: Vec<f64> = t.rows.iter().map(|r| r.height).collect();
    assert_eq!(heights.len(), 3);
    // Grid heights win over the smaller minimum heights (400 master units = 50 pt each).
    assert!(close(heights[0], 50.0) && close(heights[1], 50.0) && close(heights[2], 100.0), "{heights:?}");
}

#[test]
fn table_cells_keep_text_fill_and_merges() {
    let p = import(1);
    let t = the_table(&p);
    let text = |r, c| t.cell(r, c).unwrap().text.text();
    assert_eq!((text(0, 0).as_str(), text(0, 1).as_str()), ("A", "B"));
    assert_eq!((text(1, 0).as_str(), text(1, 1).as_str()), ("C", "D"));
    assert_eq!(text(2, 1), "E");
    assert_eq!(t.cell(0, 1).unwrap().fill, Some(Fill::solid(ColorRef::rgb(Rgba::rgb(0xFF, 0, 0)))));
    let c = t.cell(1, 0).unwrap();
    assert_eq!((c.row_span, c.grid_span), (2, 1));
    assert!(t.cell(2, 0).unwrap().v_merge);
    assert!(t.cell(2, 0).unwrap().is_covered());
    assert!(!t.cell(1, 1).unwrap().is_covered());
}

#[test]
fn table_border_lines_become_cell_borders() {
    let p = import(1);
    let t = the_table(&p);
    let blue = Some(Fill::solid(ColorRef::rgb(Rgba::rgb(0, 0, 0xFF))));
    // Borders are left, right, top, bottom: the line is under row 0 and over row 1.
    for (r, c, side) in [(0, 0, 3), (0, 1, 3), (1, 0, 2), (1, 1, 2)] {
        let b = t.cell(r, c).unwrap().borders[side].as_ref().unwrap_or_else(|| panic!("no border at ({r},{c}) side {side}"));
        assert_eq!(b.fill, blue, "({r},{c})");
        assert_eq!(b.width, Some(2.0), "({r},{c})");
    }
    // Edges without a line get no explicit border.
    assert!(t.cell(2, 1).unwrap().borders[3].is_none());
}

/// `fIsTableRTL` (bit 2) marks the table right-to-left.
#[test]
fn the_rtl_flag_is_kept() {
    assert_eq!(the_table(&import(1 | 4)).rtl, Some(true));
}
