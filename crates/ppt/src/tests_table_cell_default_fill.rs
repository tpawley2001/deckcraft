//! Table cells (rectangles in a group whose `tableProperties` has `fIsTable`, [MS-ODRAW] 2.3.4.36)
//! that turn their fill on but store no `fillColor` (0x0181, [MS-ODRAW] 2.3.7.2) are white, as
//! PowerPoint draws them, not the drawing defaults' colour (the colour a newly drawn shape gets).
#![allow(clippy::unwrap_used)]

use deckcraft_model::{ColorRef, Fill, Presentation, Rgba, ShapeKind, Table};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, le32, slide_atom, streams_with_dgg, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const TABLE_PROPERTIES: u16 = 0x039F;
/// fFilled = 1, fNoFillHitTest = 1 with their use bits (as real files store it).
const FILLED: u32 = 0x0015_0011;
/// fUsefFilled set, fFilled = 0.
const UNFILLED: u32 = 0x0010_0000;
/// The drawing defaults' fill colour: #336699 (OfficeArtCOLORREF is 0x00BBGGRR).
const DEFAULT_BLUE: u32 = 0x0099_6633;
const RED: u32 = 0x0000_00FF;

/// A cell rectangle at child anchor `rect` with `own` as its FOPT.
fn cell(spid: u32, rect: [u32; 4], text: &str, own: &[(u16, u32)]) -> Vec<u8> {
    let kids = vec![fsp(1, spid, 0xA02), fopt(own), atom(rt::CHILD_ANCHOR, 0, &le32(&rect)), text_box(4, text, &[])];
    container(rt::SP_CONTAINER, 0, &kids)
}

/// A 2 x 2 table at (100, 100) pt, 400 x 100 pt (master units, 8 per point), cells A B / C D.
fn table(a: &[(u16, u32)], b: &[(u16, u32)], c: &[(u16, u32)], d: &[(u16, u32)]) -> Vec<u8> {
    let group = container(
        rt::SP_CONTAINER,
        0,
        &[atom(rt::FSPGR, 1, &le32(&[800, 800, 4000, 1600])), fsp(0, 2060, 0x201), fopt(&[(TABLE_PROPERTIES, 1)]), anchor(800, 800, 4000, 1600)],
    );
    container(
        rt::SPGR_CONTAINER,
        0,
        &[
            group,
            cell(2061, [800, 800, 2400, 1200], "A", a),
            cell(2062, [2400, 800, 4000, 1200], "B", b),
            cell(2063, [800, 1200, 2400, 1600], "C", c),
            cell(2064, [2400, 1200, 4000, 1600], "D", d),
        ],
    )
}

/// One slide holding `table`, with drawing defaults that fill new shapes #336699.
fn import(table: Vec<u8>) -> Presentation {
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[table])]);
    let defaults = fopt(&[(prop::FILL_COLOR, DEFAULT_BLUE), (prop::FILL_BOOLS, 0x0010_0010)]);
    let (cu, doc, pics) = streams_with_dgg(0xE391_C05F, slide, &[], &[], &[defaults]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn the_table(p: &Presentation) -> &Table {
    match &p.slides[0].shapes[0].kind {
        ShapeKind::Table(t) => t,
        other => panic!("expected a table, got {other:?}"),
    }
}

fn solid(r: u8, g: u8, b: u8) -> Option<Fill> {
    Some(Fill::solid(ColorRef::rgb(Rgba::rgb(r, g, b))))
}

fn fills() -> Vec<Option<Fill>> {
    let p =
        import(table(&[(prop::FILL_BOOLS, FILLED)], &[(prop::FILL_BOOLS, FILLED), (prop::FILL_COLOR, RED)], &[(prop::FILL_BOOLS, UNFILLED)], &[]));
    let t = the_table(&p);
    [(0, 0), (0, 1), (1, 0), (1, 1)].iter().map(|&(r, c)| t.cell(r, c).unwrap().fill.clone()).collect()
}

#[test]
fn filled_cell_without_colour_is_white() {
    assert_eq!(fills()[0], solid(0xFF, 0xFF, 0xFF));
}

#[test]
fn cell_with_no_fill_booleans_is_white() {
    assert_eq!(fills()[3], solid(0xFF, 0xFF, 0xFF));
}

#[test]
fn cell_own_colour_wins() {
    assert_eq!(fills()[1], solid(0xFF, 0, 0));
}

#[test]
fn unfilled_cell_has_no_fill() {
    let f = &fills()[2];
    assert!(f.as_ref().is_none_or(|f| *f == Fill::None), "{f:?}");
}
