//! Fill types of stored .ppt shapes that store no `fillType` (0x0180, [MS-ODRAW] 2.3.7.1, default 0
//! = solid) of their own or from their master shape.
//!
//! The drawing defaults in the `OfficeArtDggContainer` describe newly drawn shapes. PowerPoint draws
//! a stored shape without a `fillType` solid, whatever fill type (pattern, gradient) the drawing
//! defaults give (measured on PowerPoint's PDF render of .ppt decks whose defaults are a pattern:
//! a master rectangle storing only `fillColor` #FC0128 and fFilled is solid #FC0128).
#![allow(clippy::unwrap_used)]

use deckcraft_model::{ColorRef, Fill, Presentation, Rgba, Shape};

use super::{MASTER_ID, anchor, fopt, fsp, slide_atom, streams_with_dgg, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const RECTANGLE: u16 = 1;
const TEXT_BOX: u16 = 202;
/// TextHeaderAtom text type "other".
const OTHER: u32 = 4;
/// fFilled = 1 with fUsefFilled = 1 ([MS-ODRAW] 2.3.7.43).
const FILLED: u32 = 0x0010_0010;
/// msofillPattern and msofillShadeScale ([MS-ODRAW] 2.4.15).
const PATTERN: u32 = 1;
const SHADE_SCALE: u32 = 7;
/// #336699 and #FF0000 and #006666 as OfficeArtCOLORREF (0x00BBGGRR).
const BLUE: u32 = 0x0099_6633;
const RED: u32 = 0x0000_00FF;
const TEAL: u32 = 0x0066_6600;
/// fillFocus 100.
const FOCUS_100: u32 = 100;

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

#[test]
fn default_fill_type_gradient_default_is_not_used() {
    let defaults = [(prop::FILL_TYPE, SHADE_SCALE), (prop::FILL_COLOR, BLUE), (prop::FILL_BOOLS, FILLED)];
    let own = [(prop::FILL_COLOR, RED), (prop::FILL_BOOLS, FILLED)];
    let p = import(&[shape(2049, RECTANGLE, "Bar", &own)], &defaults);
    assert_eq!(shape_with(&p, "Bar").fill, Some(solid(0xFF, 0, 0)));
}

#[test]
fn default_fill_type_pattern_default_is_not_used() {
    let defaults = [(prop::FILL_TYPE, PATTERN), (prop::FILL_BLIP, 1), (prop::FILL_COLOR, BLUE), (prop::FILL_BOOLS, FILLED)];
    let own = [(prop::FILL_COLOR, RED), (prop::FILL_BOOLS, FILLED)];
    let p = import(&[shape(2049, RECTANGLE, "Bar", &own)], &defaults);
    assert_eq!(shape_with(&p, "Bar").fill, Some(solid(0xFF, 0, 0)));
}

#[test]
fn default_fill_type_text_box_is_solid_white() {
    let defaults = [(prop::FILL_TYPE, SHADE_SCALE), (prop::FILL_COLOR, BLUE), (prop::FILL_BOOLS, FILLED)];
    let p = import(&[shape(2049, TEXT_BOX, "Note", &[(prop::FILL_BOOLS, FILLED)])], &defaults);
    assert_eq!(shape_with(&p, "Note").fill, Some(solid(0xFF, 0xFF, 0xFF)));
}

#[test]
fn default_fill_type_own_fill_type_wins() {
    let defaults = [(prop::FILL_TYPE, PATTERN), (prop::FILL_BLIP, 1), (prop::FILL_BOOLS, FILLED)];
    let own = [(prop::FILL_BOOLS, FILLED), (prop::FILL_TYPE, SHADE_SCALE), (prop::FILL_COLOR, TEAL), (prop::FILL_FOCUS, FOCUS_100)];
    let p = import(&[shape(2049, RECTANGLE, "Shade", &own)], &defaults);
    let fill = shape_with(&p, "Shade").fill.clone();
    assert!(matches!(fill, Some(Fill::Gradient(_))), "{fill:?}");
}
