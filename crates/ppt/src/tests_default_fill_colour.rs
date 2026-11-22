//! Fill colours of stored .ppt backgrounds and text boxes that turn their fill on but store no
//! `fillColor` (0x0181, [MS-ODRAW] 2.3.7.2).
//!
//! The default shape properties in the `OfficeArtDggContainer` are the ones a newly drawn shape gets.
//! PowerPoint paints a stored background, or a stored text box (`msosptTextBox`, 202), that has no
//! `fillColor` of its own (or from its master shape) in `fillColor`'s default value, white, whatever
//! fill colour the drawing defaults give newly drawn shapes. Autoshapes too (tests_autoshape_default_fill.rs).
#![allow(clippy::unwrap_used)]

use deckcraft_model::{Background, ColorRef, Fill, Presentation, Rgba, Shape};

use super::{MASTER_ID, anchor, fopt, fsp, slide_atom, streams_with_dgg, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const TEXT_BOX: u16 = 202;
const RECTANGLE: u16 = 1;
/// TextHeaderAtom text type "other" (a text box's text).
const OTHER: u32 = 4;
/// fFilled = 1 with fUsefFilled = 1 ([MS-ODRAW] 2.3.7.43).
const FILLED: u32 = 0x0010_0010;
/// The drawing defaults' fill colour: #336699 (OfficeArtCOLORREF is 0x00BBGGRR).
const DEFAULT_BLUE: u32 = 0x0099_6633;
/// Scheme index 4 (the colour scheme's "fills" colour; #00CC00 in the test master's scheme).
const SCHEME_FILLS: u32 = 0x0800_0004;
/// Red, #FF0000.
const RED: u32 = 0x0000_00FF;

/// One slide that keeps the master's objects and scheme but has its own background (`bg_own` is the
/// background shape's FOPT, `None` for no background) and `shapes`; `defaults` is the drawing's
/// default FOPT.
fn import(bg_own: Option<&[(u16, u32)]>, shapes: &[Vec<u8>], defaults: &[(u16, u32)]) -> Presentation {
    let patriarch = container(rt::SP_CONTAINER, 0, &[atom(rt::FSPGR, 1, &[0; 16]), fsp(0, 1024, 0x5)]);
    let mut tree = vec![patriarch];
    tree.extend_from_slice(shapes);
    let mut dg = vec![container(rt::SPGR_CONTAINER, 0, &tree)];
    // fMasterBackground off (bit 2) when the slide stores its own background.
    let mut flags = 0x7;
    if let Some(own) = bg_own {
        dg.push(container(rt::SP_CONTAINER, 0, &[fsp(1, 1025, 0x400 | 0x800), fopt(own)]));
        flags = 0x3;
    }
    let drawing = container(rt::DRAWING, 0, &[container(rt::DG_CONTAINER, 0, &dg)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, flags), drawing]);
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

#[test]
fn default_fill_colour_background_without_colour_is_white() {
    let p = import(Some(&[(prop::FILL_BOOLS, FILLED)]), &[], &[(prop::FILL_COLOR, SCHEME_FILLS), (prop::FILL_BOOLS, FILLED)]);
    assert_eq!(p.slides[0].background, Some(Background::fill(solid(0xFF, 0xFF, 0xFF))));
}

#[test]
fn default_fill_colour_background_own_colour_wins() {
    let own = [(prop::FILL_COLOR, RED), (prop::FILL_BOOLS, FILLED)];
    let p = import(Some(&own), &[], &[(prop::FILL_COLOR, SCHEME_FILLS), (prop::FILL_BOOLS, FILLED)]);
    assert_eq!(p.slides[0].background, Some(Background::fill(solid(0xFF, 0, 0))));
}

#[test]
fn default_fill_colour_text_box_without_colour_is_white() {
    let p = import(None, &[shape(2049, TEXT_BOX, "Al film", &[(prop::FILL_BOOLS, FILLED)])], &[(prop::FILL_COLOR, DEFAULT_BLUE), (prop::FILL_BOOLS, FILLED)]);
    assert_eq!(shape_with(&p, "Al film").fill, Some(solid(0xFF, 0xFF, 0xFF)));
}

#[test]
fn default_fill_colour_text_box_own_colour_wins() {
    let own = [(prop::FILL_COLOR, RED), (prop::FILL_BOOLS, FILLED)];
    let p = import(None, &[shape(2049, TEXT_BOX, "Label", &own)], &[(prop::FILL_COLOR, DEFAULT_BLUE), (prop::FILL_BOOLS, FILLED)]);
    assert_eq!(shape_with(&p, "Label").fill, Some(solid(0xFF, 0, 0)));
}

#[test]
fn default_fill_colour_rectangle_without_colour_is_white() {
    let p = import(None, &[shape(2049, RECTANGLE, "Box", &[(prop::FILL_BOOLS, FILLED)])], &[(prop::FILL_COLOR, DEFAULT_BLUE), (prop::FILL_BOOLS, FILLED)]);
    assert_eq!(shape_with(&p, "Box").fill, Some(solid(0xFF, 0xFF, 0xFF)));
}

#[test]
fn default_fill_colour_text_box_without_fill_flags_is_white() {
    // No fill flags stored: fFilled's default (on) applies, and the fill colour is fillColor's default, white.
    let p = import(None, &[shape(2049, TEXT_BOX, "Plain", &[(prop::WRAP_TEXT, 2)])], &[(prop::FILL_COLOR, DEFAULT_BLUE), (prop::FILL_BOOLS, FILLED)]);
    assert_eq!(shape_with(&p, "Plain").fill, Some(solid(0xFF, 0xFF, 0xFF)));
}
