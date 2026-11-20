//! Table border lines (line shapes in a group whose `tableProperties` has `fIsTable`, [MS-ODRAW]
//! 2.3.4.36) that turn their line on but store no `lineColor` (0x01C0, [MS-ODRAW] 2.3.8.1) are
//! black, that property's default, as PowerPoint draws them, not the drawing defaults' line colour
//! (the colour a newly drawn shape gets), the same rule free line shapes already follow.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{ColorRef, Fill, Presentation, Rgba, ShapeKind, Table};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, le32, slide_atom, streams_with_dgg, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const TABLE_PROPERTIES: u16 = 0x039F;
/// fLine = 1 with its use bit (fUsefLine), as real files store it.
const LINE_ON: u32 = 0x0008_0008;
/// The drawing defaults' line colour: white (OfficeArtCOLORREF is 0x00BBGGRR).
const DEFAULT_WHITE: u32 = 0x00FF_FFFF;
const RED: u32 = 0x0000_00FF;
/// 2 pt in EMU.
const TWO_PT: u32 = 25_400;

/// A cell rectangle at child anchor `rect`.
fn cell(spid: u32, rect: [u32; 4], text: &str) -> Vec<u8> {
    let kids = vec![fsp(1, spid, 0xA02), fopt(&[]), atom(rt::CHILD_ANCHOR, 0, &le32(&rect)), text_box(4, text, &[])];
    container(rt::SP_CONTAINER, 0, &kids)
}

/// A line shape (msosptLine, 20) at child anchor `rect` with `own` as its FOPT.
fn line(spid: u32, rect: [u32; 4], own: &[(u16, u32)]) -> Vec<u8> {
    container(rt::SP_CONTAINER, 0, &[fsp(20, spid, 0xA02), fopt(own), atom(rt::CHILD_ANCHOR, 0, &le32(&rect))])
}

/// A 2 x 2 table at (100, 100) pt, 400 x 100 pt (master units, 8 per point), cells A B / C D,
/// with one border line under row 0 (y = 1200) carrying `own` as its FOPT.
fn table(own: &[(u16, u32)]) -> Vec<u8> {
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
            cell(2061, [800, 800, 2400, 1200], "A"),
            cell(2062, [2400, 800, 4000, 1200], "B"),
            cell(2063, [800, 1200, 2400, 1600], "C"),
            cell(2064, [2400, 1200, 4000, 1600], "D"),
            line(2065, [800, 1200, 4000, 1200], own),
        ],
    )
}

/// One slide holding `shapes`, with drawing defaults whose line colour is white.
fn import(shapes: &[Vec<u8>]) -> Presentation {
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, shapes)]);
    let defaults = fopt(&[(prop::LINE_COLOR, DEFAULT_WHITE), (prop::LINE_BOOLS, LINE_ON)]);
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

/// The border fills on both sides of the line: row 0's bottom (side 3) and row 1's top (side 2),
/// in both columns.
fn border_fills(own: &[(u16, u32)]) -> Vec<Option<Fill>> {
    let p = import(&[table(own)]);
    let t = the_table(&p);
    [(0, 0, 3), (0, 1, 3), (1, 0, 2), (1, 1, 2)]
        .iter()
        .map(|&(r, c, side)| {
            t.cell(r, c).unwrap().borders[side].as_ref().unwrap_or_else(|| panic!("no border at ({r},{c}) side {side}")).fill.clone()
        })
        .collect()
}

#[test]
fn border_line_without_colour_is_black() {
    for (i, f) in border_fills(&[(prop::LINE_BOOLS, LINE_ON), (prop::LINE_WIDTH, TWO_PT)]).into_iter().enumerate() {
        assert_eq!(f, solid(0, 0, 0), "edge {i}");
    }
}

#[test]
fn border_line_without_any_line_properties_is_black() {
    // No line booleans either: the line is on through the drawing defaults, still black.
    for (i, f) in border_fills(&[]).into_iter().enumerate() {
        assert_eq!(f, solid(0, 0, 0), "edge {i}");
    }
}

#[test]
fn border_line_keeps_its_own_colour() {
    for (i, f) in border_fills(&[(prop::LINE_BOOLS, LINE_ON), (prop::LINE_COLOR, RED)]).into_iter().enumerate() {
        assert_eq!(f, solid(0xFF, 0, 0), "edge {i}");
    }
}

#[test]
fn border_line_width_is_unchanged() {
    let p = import(&[table(&[(prop::LINE_BOOLS, LINE_ON), (prop::LINE_WIDTH, TWO_PT)])]);
    assert_eq!(the_table(&p).cell(0, 0).unwrap().borders[3].as_ref().unwrap().width, Some(2.0));
}

#[test]
fn line_outside_a_table_is_black_too() {
    // Guard: a free line shape without a colour of its own is already black (the importer's
    // existing rule for stored line shapes); table borders now match it.
    let free = container(rt::SP_CONTAINER, 0, &[fsp(20, 2070, 0xA00), fopt(&[(prop::LINE_BOOLS, LINE_ON)]), anchor(800, 2000, 4000, 2000)]);
    let p = import(&[free]);
    let l = p.slides[0].shapes[0].line.as_ref().expect("a line");
    assert_eq!(l.fill, solid(0, 0, 0));
}
