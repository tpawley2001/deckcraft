//! Back colours of stored .ppt shapes that store no `fillBackColor` (0x0183, [MS-ODRAW] 2.3.7.4,
//! default 0x00FFFFFF white).
//!
//! The default shape properties in the `OfficeArtDggContainer` are the ones a newly drawn shape gets.
//! PowerPoint draws a stored rectangle with a gradient from its `fillColor` and no `fillBackColor` of
//! its own as fading to white, even when the drawing defaults store a back colour (observed in
//! PowerPoint's PDF export of a legacy deck whose defaults store scheme colour 0, black). Autoshapes
//! without a `fillColor` of their own fill white, the property's default, too.
#![allow(clippy::unwrap_used)]

use deckcraft_model::style::{Fill, Gradient};
use deckcraft_model::{ColorRef, Presentation, Rgba};

use super::{MASTER_ID, anchor, fopt, fsp, slide_atom, streams_with_dgg, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const RECTANGLE: u16 = 1;
/// TextHeaderAtom text type "other".
const OTHER: u32 = 4;
/// fFilled = 1 with fUsefFilled = 1 ([MS-ODRAW] 2.3.7.43).
const FILLED: u32 = 0x0010_0010;
/// fillType msofillShadeScale (7): a linear gradient.
const SHADE_SCALE: u32 = 7;
/// fillFocus 100: fill colour at the start, back colour at the end.
const FOCUS_100: u32 = 100;
/// Teal #006666 (OfficeArtCOLORREF is 0x00BBGGRR).
const TEAL: u32 = 0x0066_6600;
/// Red #FF0000.
const RED: u32 = 0x0000_00FF;
/// A scheme colour: index 1, black in the test master's scheme (the observed deck stored index 0,
/// its background, which is black there; index 0 is white in the test master).
const SCHEME_BLACK: u32 = 0x0800_0001;
/// #336699.
const DEFAULT_BLUE: u32 = 0x0099_6633;

fn import(own: &[(u16, u32)], defaults: &[(u16, u32)]) -> Presentation {
    let patriarch = container(rt::SP_CONTAINER, 0, &[atom(rt::FSPGR, 1, &[0; 16]), fsp(0, 1024, 0x5)]);
    let shape = container(
        rt::SP_CONTAINER,
        0,
        &[fsp(RECTANGLE, 1026, 0xA00), fopt(own), anchor(0, 0, 5760, 4320), text_box(OTHER, "Box", &[])],
    );
    let dg = vec![container(rt::SPGR_CONTAINER, 0, &[patriarch, shape])];
    let drawing = container(rt::DRAWING, 0, &[container(rt::DG_CONTAINER, 0, &dg)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing]);
    let (cu, doc, pics) = streams_with_dgg(0xE391_C05F, slide, &[], &[], &[fopt(defaults)]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn fill_of(p: &Presentation) -> Fill {
    let s = p.slides[0]
        .shapes
        .iter()
        .find(|s| s.text.as_ref().is_some_and(|t| t.text() == "Box"))
        .expect("the rectangle imports");
    s.fill.clone().expect("the rectangle has a fill")
}

/// The gradient's (position, colour) stops.
fn stops(p: &Presentation) -> Vec<(f64, ColorRef)> {
    let Fill::Gradient(Gradient { stops, .. }) = fill_of(p) else { panic!("not a gradient: {:?}", fill_of(p)) };
    stops.into_iter().map(|s| (s.pos, s.color)).collect()
}

fn rgb(r: u8, g: u8, b: u8) -> ColorRef {
    ColorRef::rgb(Rgba::rgb(r, g, b))
}

fn gradient(own_back: Option<u32>) -> Vec<(u16, u32)> {
    let mut v = vec![(prop::FILL_BOOLS, FILLED), (prop::FILL_TYPE, SHADE_SCALE), (prop::FILL_COLOR, TEAL), (prop::FILL_FOCUS, FOCUS_100)];
    if let Some(b) = own_back {
        v.push((prop::FILL_BACK_COLOR, b));
    }
    v
}

#[test]
fn default_back_colour_scheme_default_is_not_used() {
    let p = import(&gradient(None), &[(prop::FILL_COLOR, DEFAULT_BLUE), (prop::FILL_BACK_COLOR, SCHEME_BLACK)]);
    assert_eq!(stops(&p), vec![(0.0, rgb(0x00, 0x66, 0x66)), (1.0, rgb(0xFF, 0xFF, 0xFF))]);
}

#[test]
fn default_back_colour_rgb_default_is_not_used() {
    let p = import(&gradient(None), &[(prop::FILL_BACK_COLOR, RED)]);
    assert_eq!(stops(&p), vec![(0.0, rgb(0x00, 0x66, 0x66)), (1.0, rgb(0xFF, 0xFF, 0xFF))]);
}

#[test]
fn default_back_colour_own_back_colour_wins() {
    let p = import(&gradient(Some(RED)), &[(prop::FILL_BACK_COLOR, SCHEME_BLACK)]);
    assert_eq!(stops(&p), vec![(0.0, rgb(0x00, 0x66, 0x66)), (1.0, rgb(0xFF, 0, 0))]);
}

#[test]
fn default_back_colour_solid_rectangle_keeps_the_defaults_fill_colour() {
    let p = import(&[(prop::FILL_BOOLS, FILLED)], &[(prop::FILL_COLOR, DEFAULT_BLUE), (prop::FILL_BACK_COLOR, SCHEME_BLACK)]);
    // The defaults' fill colour describes newly drawn shapes only: a stored rectangle without a
    // `fillColor` of its own fills white ([MS-ODRAW] 2.3.7.2), as PowerPoint draws it.
    assert_eq!(fill_of(&p), Fill::solid(rgb(0xFF, 0xFF, 0xFF)));
}
