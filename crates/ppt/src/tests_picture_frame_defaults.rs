//! Picture frames (FSP shape type 75, `msosptPictureFrame`) and the drawing defaults' fill and line
//! booleans (FillStyleBooleanProperties 0x01BF `fFilled`, LineStyleBooleanProperties 0x01FF `fLine`,
//! [MS-ODRAW] 2.3.7.43 / 2.3.8.38).
//!
//! The default FOPT in the `OfficeArtDggContainer` describes newly drawn autoshapes; PowerPoint does
//! not give a picture that stores no fill or line booleans of its own a fill or an outline from it.
#![allow(clippy::unwrap_used)]

use deckcraft_model::style::{Fill, Line};
use deckcraft_model::{Presentation, Shape};

use super::{MASTER_ID, anchor, fopt, fsp, slide_atom, streams_with_dgg};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

/// Drawing defaults as PowerPoint 2000-2003 writes them: filled with the scheme fill colour,
/// outlined with the scheme line colour.
const DEFAULTS: &[(u16, u32)] =
    &[(prop::FILL_COLOR, 0x0800_0004), (prop::FILL_BOOLS, 0x0010_0010), (prop::LINE_COLOR, 0x0800_0001), (prop::LINE_BOOLS, 0x0008_0008)];

/// One slide holding one shape of `shape_type` (spid 2050) with its own FOPT `own`.
fn import(shape_type: u16, own: &[(u16, u32)], defaults: Option<&[(u16, u32)]>) -> Presentation {
    let patriarch = container(rt::SP_CONTAINER, 0, &[atom(rt::FSPGR, 1, &[0; 16]), fsp(0, 1024, 0x5)]);
    let mut kids = vec![fsp(shape_type, 2050, 0xA00)];
    if !own.is_empty() {
        kids.push(fopt(own));
    }
    kids.push(anchor(800, 800, 4000, 2400));
    let shape = container(rt::SP_CONTAINER, 0, &kids);
    let drawing = container(rt::DRAWING, 0, &[container(rt::DG_CONTAINER, 0, &[container(rt::SPGR_CONTAINER, 0, &[patriarch, shape])])]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing]);
    let dgg: Vec<Vec<u8>> = defaults.map(|d| vec![fopt(d)]).unwrap_or_default();
    let (cu, doc, pics) = streams_with_dgg(0xE391_C05F, slide, &[], &[], &dgg);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn only_shape(p: &Presentation) -> &Shape {
    assert_eq!(p.slides[0].shapes.len(), 1, "one shape on the slide");
    &p.slides[0].shapes[0]
}

fn has_fill(s: &Shape) -> bool {
    s.fill.as_ref().is_some_and(|f| !f.is_none())
}

fn has_line(s: &Shape) -> bool {
    s.line.as_ref().and_then(|l: &Line| l.fill.as_ref()).is_some_and(|f: &Fill| !f.is_none())
}

#[test]
fn a_plain_picture_has_no_fill_and_no_outline() {
    let p = import(75, &[(prop::PIB, 1)], Some(DEFAULTS));
    let s = only_shape(&p);
    assert!(matches!(s.kind, deckcraft_model::ShapeKind::Picture { .. }), "imports as a picture");
    assert!(!has_fill(s), "picture took the drawing defaults' fill: {:?}", s.fill);
    assert!(!has_line(s), "picture took the drawing defaults' outline: {:?}", s.line);
}

#[test]
fn a_picture_that_turns_its_fill_on_keeps_it() {
    let p = import(75, &[(prop::PIB, 1), (prop::FILL_COLOR, 0x0000_00FF), (prop::FILL_BOOLS, 0x0010_0010)], Some(DEFAULTS));
    let s = only_shape(&p);
    assert!(has_fill(s), "own fFilled = 1 must fill: {:?}", s.fill);
    assert!(!has_line(s), "no own fLine: no outline: {:?}", s.line);
}

#[test]
fn a_picture_that_turns_its_line_on_keeps_it() {
    let p = import(75, &[(prop::PIB, 1), (prop::LINE_COLOR, 0x0000_00FF), (prop::LINE_BOOLS, 0x0008_0008)], Some(DEFAULTS));
    let s = only_shape(&p);
    assert!(!has_fill(s), "no own fFilled: no fill: {:?}", s.fill);
    assert!(has_line(s), "own fLine = 1 must outline: {:?}", s.line);
}

#[test]
fn a_picture_without_drawing_defaults_has_no_fill_and_no_outline() {
    let p = import(75, &[(prop::PIB, 1)], None);
    let s = only_shape(&p);
    assert!(!has_fill(s), "{:?}", s.fill);
    assert!(!has_line(s), "{:?}", s.line);
}

#[test]
fn other_shapes_still_take_the_drawing_defaults() {
    let p = import(1, &[], Some(DEFAULTS));
    let s = only_shape(&p);
    assert!(has_fill(s), "a rectangle keeps the defaults' fill: {:?}", s.fill);
    assert!(has_line(s), "a rectangle keeps the defaults' outline: {:?}", s.line);
}
