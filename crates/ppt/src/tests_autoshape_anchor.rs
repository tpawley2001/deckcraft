//! Non-placeholder shapes other than text boxes (rectangles, rounded rectangles, ellipses...) and the
//! drawing defaults' `AnchorText` (0x0087, `MSOANCHOR`, [MS-ODRAW] 2.3.21.2).
//!
//! The default shape properties in the `OfficeArtDggContainer` are the ones a newly drawn shape gets.
//! PowerPoint draws the text of a stored shape that has no `AnchorText` of its own (or from its master
//! shape) from the top of the box, the property's default, even when those defaults say middle or bottom.
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::{Anchor, BodyProps};
use deckcraft_model::{Presentation, Shape};

use super::{MASTER_ID, anchor, fopt, fsp, slide_atom, streams_with_dgg, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const RECTANGLE: u16 = 1;
const ROUND_RECTANGLE: u16 = 2;
const ELLIPSE: u16 = 3;
/// TextHeaderAtom text type "other" (a shape's own text).
const OTHER: u32 = 4;

/// One slide holding `shapes`, with `defaults` as the drawing's default FOPT.
fn import(shapes: &[Vec<u8>], defaults: &[(u16, u32)]) -> Presentation {
    let patriarch = container(rt::SP_CONTAINER, 0, &[atom(rt::FSPGR, 1, &[0; 16]), fsp(0, 1024, 0x5)]);
    let mut tree = vec![patriarch];
    tree.extend_from_slice(shapes);
    let drawing = container(rt::DRAWING, 0, &[container(rt::DG_CONTAINER, 0, &[container(rt::SPGR_CONTAINER, 0, &tree)])]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing]);
    let (cu, doc, pics) = streams_with_dgg(0xE391_C05F, slide, &[], &[], &[fopt(defaults)]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// A non-placeholder shape of `shape_type` holding `text`; `own` is its own FOPT (none when empty).
fn shape(spid: u32, shape_type: u16, text: &str, own: &[(u16, u32)]) -> Vec<u8> {
    let mut kids = vec![fsp(shape_type, spid, 0xA00)];
    if !own.is_empty() {
        kids.push(fopt(own));
    }
    kids.push(anchor(960, 192, 5664, 4176));
    kids.push(text_box(OTHER, text, &[]));
    container(rt::SP_CONTAINER, 0, &kids)
}

fn body_of<'p>(p: &'p Presentation, text: &str) -> &'p BodyProps {
    let s: &Shape = p.slides[0]
        .shapes
        .iter()
        .find(|s| s.text.as_ref().is_some_and(|t| t.text() == text))
        .unwrap_or_else(|| panic!("no shape with text {text:?}"));
    &s.text.as_ref().unwrap().body
}

const MIDDLE: &[(u16, u32)] = &[(prop::ANCHOR_TEXT, 1)];
const BOTTOM: &[(u16, u32)] = &[(prop::ANCHOR_TEXT, 2)];
const TOP: &[(u16, u32)] = &[(prop::ANCHOR_TEXT, 0)];

#[test]
fn rectangle_without_anchor_ignores_middle_drawing_default() {
    let p = import(&[shape(2049, RECTANGLE, "X## Spacecraft Separation", &[(prop::WRAP_TEXT, 0)])], MIDDLE);
    let b = body_of(&p, "X## Spacecraft Separation");
    assert_eq!(b.anchor, Some(Anchor::Top));
    assert_eq!(b.anchor_ctr, Some(false));
}

#[test]
fn rectangle_without_anchor_ignores_bottom_drawing_default() {
    let p = import(&[shape(2049, RECTANGLE, "Caption", &[(prop::WRAP_TEXT, 0)])], BOTTOM);
    assert_eq!(body_of(&p, "Caption").anchor, Some(Anchor::Top));
}

#[test]
fn other_autoshapes_without_anchor_are_top() {
    let p = import(
        &[shape(2049, ROUND_RECTANGLE, "Rounded", &[(prop::WRAP_TEXT, 0)]), shape(2050, ELLIPSE, "Oval", &[(prop::WRAP_TEXT, 0)])],
        MIDDLE,
    );
    assert_eq!(body_of(&p, "Rounded").anchor, Some(Anchor::Top));
    assert_eq!(body_of(&p, "Oval").anchor, Some(Anchor::Top));
}

#[test]
fn rectangle_own_middle_anchor_wins() {
    let p = import(&[shape(2049, RECTANGLE, "Centred", &[(prop::ANCHOR_TEXT, 1)])], TOP);
    let b = body_of(&p, "Centred");
    assert_eq!(b.anchor, Some(Anchor::Middle));
    assert_eq!(b.anchor_ctr, Some(false));
}

#[test]
fn rectangle_own_middle_centred_anchor_wins() {
    let p = import(&[shape(2049, RECTANGLE, "Both", &[(prop::ANCHOR_TEXT, 4)])], TOP);
    let b = body_of(&p, "Both");
    assert_eq!(b.anchor, Some(Anchor::Middle));
    assert_eq!(b.anchor_ctr, Some(true));
}

#[test]
fn rectangle_own_bottom_anchor_wins_over_middle_default() {
    let p = import(&[shape(2049, RECTANGLE, "Low", &[(prop::ANCHOR_TEXT, 2)])], MIDDLE);
    assert_eq!(body_of(&p, "Low").anchor, Some(Anchor::Bottom));
}
