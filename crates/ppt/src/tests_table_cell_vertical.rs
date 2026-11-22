//! Table cells (rectangles in a group whose `tableProperties` has `fIsTable`, [MS-ODRAW] 2.3.4.36)
//! keep their text flow (`txflTextFlow`, 0x0088, MSOTXFL) as the cell's text direction, the way a
//! `.pptx` cell keeps `a:tcPr/@vert` (ECMA-376 Part 1 §21.1.3.17). PowerPoint draws such a cell's
//! text turned; it used to be dropped, so the text ran horizontally a few letters per line.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{Presentation, ShapeKind, Table, text::TextDir};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, le32, slide_atom, streams_with_dgg, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const TABLE_PROPERTIES: u16 = 0x039F;

fn cell(spid: u32, rect: [u32; 4], text: &str, own: &[(u16, u32)]) -> Vec<u8> {
    let kids = vec![fsp(1, spid, 0xA02), fopt(own), atom(rt::CHILD_ANCHOR, 0, &le32(&rect)), text_box(4, text, &[])];
    container(rt::SP_CONTAINER, 0, &kids)
}

/// A 1 x 2 table; cell A stores `a` as its FOPT, cell B stores nothing.
fn import(a: &[(u16, u32)]) -> Presentation {
    let group = container(
        rt::SP_CONTAINER,
        0,
        &[atom(rt::FSPGR, 1, &le32(&[800, 800, 4000, 1600])), fsp(0, 2060, 0x201), fopt(&[(TABLE_PROPERTIES, 1)]), anchor(800, 800, 4000, 1600)],
    );
    let table =
        container(rt::SPGR_CONTAINER, 0, &[group, cell(2061, [800, 800, 2400, 1600], "Systems", a), cell(2062, [2400, 800, 4000, 1600], "B", &[])]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[table])]);
    let (cu, doc, pics) = streams_with_dgg(0xE391_C05F, slide, &[], &[], &[]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn the_table(p: &Presentation) -> &Table {
    match &p.slides[0].shapes[0].kind {
        ShapeKind::Table(t) => t,
        other => panic!("expected a table, got {other:?}"),
    }
}

/// (text flow of cell A, cell B) for `flow` stored on cell A (`None` = not stored).
fn dirs(flow: Option<u32>) -> (Option<TextDir>, Option<TextDir>) {
    let own: Vec<(u16, u32)> = flow.map(|v| (prop::TEXT_FLOW, v)).into_iter().collect();
    let p = import(&own);
    let t = the_table(&p);
    (t.cell(0, 0).unwrap().vertical, t.cell(0, 1).unwrap().vertical)
}

#[test]
fn no_text_flow_is_horizontal() {
    assert_eq!(dirs(None), (None, None));
}

#[test]
fn horizontal_text_flows_stay_horizontal() {
    assert_eq!(dirs(Some(0)), (None, None));
    assert_eq!(dirs(Some(4)), (None, None));
}

#[test]
fn top_to_bottom_is_vert() {
    assert_eq!(dirs(Some(1)), (Some(TextDir::Vertical), None));
}

#[test]
fn bottom_to_top_is_vert270() {
    assert_eq!(dirs(Some(2)), (Some(TextDir::Vertical270), None));
}

#[test]
fn non_rotated_vertical_flows_are_east_asian_vertical() {
    assert_eq!(dirs(Some(3)), (Some(TextDir::EaVertical), None));
    assert_eq!(dirs(Some(5)), (Some(TextDir::EaVertical), None));
}
