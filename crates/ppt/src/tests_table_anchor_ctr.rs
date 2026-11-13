//! Table cells (a group whose `tableProperties` has `fIsTable`, [MS-ODRAW] 2.3.4.36) store their text
//! anchoring in the cell shape's `anchorText` (0x0087, MSOANCHOR, [MS-ODRAW] 2.3.21.2). The `*Centered`
//! values (3, 4, 5, 8, 9) also centre the text block between the cell's left and right insets, as
//! DrawingML's `a:tcPr/@anchorCtr` (ECMA-376 Part 1 21.1.3.17) does. PowerPoint draws such a cell's
//! one-word text centred in the cell; without the flag it starts at the left inset.
#![allow(clippy::unwrap_used)]

use deckcraft_engine::render::{RenderOpts, render_slide};
use deckcraft_model::text::Anchor;
use deckcraft_model::{Presentation, ShapeKind, Table};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, le32, slide_atom, streams_with_slide, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const TABLE_PROPERTIES: u16 = 0x039F;
/// Render scale, px per point.
const SCALE: f64 = 4.0;
/// The middle cell, in points: x 240-420, y 100-160.
const CELL: (f64, f64, f64, f64) = (240.0, 100.0, 420.0, 160.0);

fn cell(spid: u32, x0: u32, x1: u32, own: &[(u16, u32)]) -> Vec<u8> {
    let kids = vec![fsp(1, spid, 0xA02), fopt(own), atom(rt::CHILD_ANCHOR, 0, &le32(&[x0, 800, x1, 1280])), text_box(4, "Mid", &[])];
    container(rt::SP_CONTAINER, 0, &kids)
}

/// A one-row table at (60, 100) pt of three 180 x 60 pt cells (master units, 8 per point); the middle
/// cell stores `own` as its FOPT.
fn import(own: &[(u16, u32)]) -> Presentation {
    let group = container(
        rt::SP_CONTAINER,
        0,
        &[atom(rt::FSPGR, 1, &le32(&[480, 800, 4800, 1280])), fsp(0, 2060, 0x201), fopt(&[(TABLE_PROPERTIES, 1)]), anchor(800, 480, 4800, 1280)],
    );
    let table = container(rt::SPGR_CONTAINER, 0, &[group, cell(2061, 480, 1920, &[]), cell(2062, 1920, 3360, own), cell(2063, 3360, 4800, &[])]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[table])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn the_table(p: &Presentation) -> &Table {
    match &p.slides[0].shapes[0].kind {
        ShapeKind::Table(t) => t,
        other => panic!("expected a table, got {other:?}"),
    }
}

/// The middle cell's (anchor, anchor_ctr).
fn anchoring(p: &Presentation) -> (Option<Anchor>, Option<bool>) {
    let c = the_table(p).cell(0, 1).unwrap();
    (c.anchor, c.anchor_ctr)
}

/// Horizontal ink extent (x0, x1) in points of the dark pixels inside the middle cell.
fn ink(p: &Presentation) -> (f64, f64) {
    let img = render_slide(p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let px = |pt: f64| (pt * SCALE).round() as u32;
    let (mut x0, mut x1) = (u32::MAX, 0);
    for y in px(CELL.1 + 1.0)..px(CELL.3 - 1.0) {
        for x in px(CELL.0 + 1.0)..px(CELL.2 - 1.0) {
            let c = img.pixel(x, y);
            if c[3] > 0 && u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2]) < 300 {
                x0 = x0.min(x);
                x1 = x1.max(x);
            }
        }
    }
    assert!(x1 >= x0, "no text ink in the cell");
    (f64::from(x0) / SCALE, f64::from(x1 + 1) / SCALE)
}

fn assert_left(p: &Presentation) {
    let (x0, _) = ink(p);
    // The left inset (7.2) plus the glyph's side bearing.
    assert!(x0 > CELL.0 + 7.2 && x0 < CELL.0 + 10.0, "ink starts at {x0}");
}

fn assert_centred(p: &Presentation) {
    let (x0, x1) = ink(p);
    let mid = (CELL.0 + CELL.2) / 2.0;
    assert!(((x0 + x1) / 2.0 - mid).abs() < 1.0, "ink {x0}-{x1}, cell centre {mid}");
}

#[test]
fn no_anchor_text_is_top_left() {
    let p = import(&[]);
    assert_eq!(anchoring(&p), (Some(Anchor::Top), None));
    assert_left(&p);
}

#[test]
fn middle_is_not_centred() {
    let p = import(&[(prop::ANCHOR_TEXT, 1)]);
    assert_eq!(anchoring(&p), (Some(Anchor::Middle), Some(false)));
    assert_left(&p);
}

#[test]
fn middle_centered_centres_the_text() {
    let p = import(&[(prop::ANCHOR_TEXT, 4)]);
    assert_eq!(anchoring(&p), (Some(Anchor::Middle), Some(true)));
    assert_centred(&p);
}

#[test]
fn top_centered_centres_the_text() {
    let p = import(&[(prop::ANCHOR_TEXT, 3)]);
    assert_eq!(anchoring(&p), (Some(Anchor::Top), Some(true)));
    assert_centred(&p);
}

#[test]
fn bottom_centered_centres_the_text() {
    let p = import(&[(prop::ANCHOR_TEXT, 5)]);
    assert_eq!(anchoring(&p), (Some(Anchor::Bottom), Some(true)));
    assert_centred(&p);
}
