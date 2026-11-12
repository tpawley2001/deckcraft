//! Fill colours of stored .ppt autoshapes (rectangles, ellipses...; not placeholders) that are filled
//! but store no `fillColor` (0x0181, [MS-ODRAW] 2.3.7.2) of their own or from their master shape.
//!
//! The drawing defaults in the `OfficeArtDggContainer` describe newly drawn shapes. PowerPoint
//! paints a stored autoshape without a `fillColor` in the property's default, white (measured on
//! PowerPoint's PDF render of 13 .ppt decks, 32 shapes, e.g. a chart backdrop rectangle), whatever
//! colour the drawing defaults give, as it already does for text boxes and backgrounds.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{ColorRef, Fill, Presentation, Rgba, Shape};

use super::{MASTER_ID, anchor, fopt, fsp, slide_atom, streams_with_dgg, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const RECTANGLE: u16 = 1;
const ELLIPSE: u16 = 3;
/// TextHeaderAtom text type "other".
const OTHER: u32 = 4;
/// fFilled = 1 with fUsefFilled = 1 ([MS-ODRAW] 2.3.7.43).
const FILLED: u32 = 0x0010_0010;
/// fFilled = 0 with fUsefFilled = 1.
const UNFILLED: u32 = 0x0010_0000;
/// The drawing defaults' fill colour: #336699 (OfficeArtCOLORREF is 0x00BBGGRR).
const DEFAULT_BLUE: u32 = 0x0099_6633;
/// Scheme index 4 (the colour scheme's "fills" colour; #00CC00 in the test master's scheme).
const SCHEME_FILLS: u32 = 0x0800_0004;
/// Red, #FF0000.
const RED: u32 = 0x0000_00FF;

/// One slide with `shapes`; `defaults` is the drawing's default FOPT.
fn import(shapes: &[Vec<u8>], defaults: &[(u16, u32)]) -> Presentation {
    let patriarch = container(rt::SP_CONTAINER, 0, &[atom(rt::FSPGR, 1, &[0; 16]), fsp(0, 1024, 0x5)]);
    let mut tree = vec![patriarch];
    tree.extend_from_slice(shapes);
    let dg = vec![container(rt::SPGR_CONTAINER, 0, &tree)];
    let drawing = container(rt::DRAWING, 0, &[container(rt::DG_CONTAINER, 0, &dg)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing]);
    let (cu, doc, pics) = streams_with_dgg(0xE391_C05F, slide, &[], &[], &[fopt(defaults)]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// A non-placeholder shape of `shape_type` holding `text`, with `own` as its FOPT.
fn shape(spid: u32, shape_type: u16, text: &str, own: &[(u16, u32)]) -> Vec<u8> {
    let kids = vec![fsp(shape_type, spid, 0xA00), fopt(own), anchor(912, 191, 5521, 1536), text_box(OTHER, text, &[])];
    container(rt::SP_CONTAINER, 0, &kids)
}

fn shape_with<'p>(p: &'p Presentation, text: &str) -> &'p Shape {
    p.slides[0]
        .shapes
        .iter()
        .find(|s| s.text.as_ref().is_some_and(|t| t.text() == text))
        .unwrap_or_else(|| panic!("no shape with text {text:?}"))
}

fn solid(r: u8, g: u8, b: u8) -> Fill {
    Fill::solid(ColorRef::rgb(Rgba::rgb(r, g, b)))
}

/// The usual PowerPoint drawing defaults: filled, in the scheme's fills colour.
fn scheme_defaults() -> Vec<(u16, u32)> {
    vec![(prop::FILL_COLOR, SCHEME_FILLS), (prop::FILL_BOOLS, FILLED)]
}

#[test]
fn autoshape_default_fill_rectangle_filled_by_defaults_is_white() {
    // The chart-backdrop case: the shape's FOPT holds only lineWidth 0; fFilled comes from the
    // drawing defaults, the colour must not.
    let p = import(&[shape(2049, RECTANGLE, "Backdrop", &[(prop::LINE_WIDTH, 0)])], &scheme_defaults());
    assert_eq!(shape_with(&p, "Backdrop").fill, Some(solid(0xFF, 0xFF, 0xFF)));
}

#[test]
fn autoshape_default_fill_ellipse_without_colour_is_white() {
    let defaults = [(prop::FILL_COLOR, DEFAULT_BLUE), (prop::FILL_BOOLS, FILLED)];
    let p = import(&[shape(2049, ELLIPSE, "Oval", &[(prop::FILL_BOOLS, FILLED)])], &defaults);
    assert_eq!(shape_with(&p, "Oval").fill, Some(solid(0xFF, 0xFF, 0xFF)));
}

#[test]
fn autoshape_default_fill_own_colour_wins() {
    let own = [(prop::FILL_COLOR, RED), (prop::FILL_BOOLS, FILLED)];
    let p = import(&[shape(2049, RECTANGLE, "Red", &own)], &scheme_defaults());
    assert_eq!(shape_with(&p, "Red").fill, Some(solid(0xFF, 0, 0)));
}

#[test]
fn autoshape_default_fill_own_scheme_colour_still_resolves() {
    let own = [(prop::FILL_COLOR, SCHEME_FILLS), (prop::FILL_BOOLS, FILLED)];
    let p = import(&[shape(2049, RECTANGLE, "Scheme", &own)], &[(prop::FILL_COLOR, DEFAULT_BLUE), (prop::FILL_BOOLS, FILLED)]);
    let fill = shape_with(&p, "Scheme").fill.clone();
    assert!(fill.is_some() && fill != Some(solid(0xFF, 0xFF, 0xFF)) && fill != Some(solid(0x33, 0x66, 0x99)), "{fill:?}");
}

#[test]
fn autoshape_default_fill_unfilled_rectangle_has_no_fill() {
    let p = import(&[shape(2049, RECTANGLE, "Hollow", &[(prop::FILL_BOOLS, UNFILLED)])], &scheme_defaults());
    let fill = shape_with(&p, "Hollow").fill.clone();
    assert!(fill.as_ref().is_none_or(|f| *f == Fill::None), "{fill:?}");
}
