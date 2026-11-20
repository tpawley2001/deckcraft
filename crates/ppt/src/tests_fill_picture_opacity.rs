//! `fillOpacity` (0x0182, [MS-ODRAW] 2.3.7.4, 16.16 fixed point) on .ppt texture (fillType 2) and picture
//! (fillType 3) fills of shapes: the picture is faded by that opacity, as PowerPoint draws it. Backgrounds are
//! left unchanged (not measured).
#![allow(clippy::unwrap_used)]

use deckcraft_model::style::Fill;
use deckcraft_model::{Background, Presentation};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, slide_atom, streams_with_slide};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::container;

/// fUsefFilled | fFilled (+ fUsefHitTestFill | fHitTestFill as real decks store it).
const FILLED: u32 = 0x0012_0012;

/// One slide with its own background (`bg` FOPT) and one shape (`shape` FOPT).
fn import(bg: &[(u16, u32)], shape: &[(u16, u32)]) -> Presentation {
    let bg = container(rt::SP_CONTAINER, 0, &[fsp(1, 1025, 0x400 | 0x800), fopt(bg)]);
    let sh = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), fopt(shape), anchor(800, 800, 4000, 2400)]);
    // Slide flags 0x3: own background (no fMasterBackground).
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x3), drawing(Some(bg), &[sh])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

const BG_SOLID: [(u16, u32); 2] = [(prop::FILL_BOOLS, FILLED), (prop::FILL_COLOR, 0x00FF_FFFF)];

fn shape_alpha(fill_type: u32, opacity: Option<u32>) -> Option<f64> {
    let mut shape = vec![(prop::FILL_TYPE, fill_type), (prop::FILL_BLIP, 1), (prop::FILL_BOOLS, FILLED)];
    if let Some(o) = opacity {
        shape.push((prop::FILL_OPACITY, o));
    }
    let p = import(&BG_SOLID, &shape);
    match p.slides[0].shapes.first().and_then(|s| s.fill.clone()) {
        Some(Fill::Picture(pf)) => pf.alpha,
        other => panic!("shape fill is not a picture: {other:?}"),
    }
}

fn close(got: Option<f64>, want: f64) {
    let g = got.unwrap_or_else(|| panic!("alpha is None, want {want}"));
    assert!((g - want).abs() < 1e-4, "alpha {g}, want {want}");
}

#[test]
fn texture_fill_half_opacity() {
    close(shape_alpha(2, Some(0x8000)), 0.5);
}

#[test]
fn texture_fill_low_opacity() {
    close(shape_alpha(2, Some(0x2B85)), 0.170_00);
}

#[test]
fn picture_fill_opacity() {
    close(shape_alpha(3, Some(0x851F)), 0.520_00);
}

#[test]
fn texture_fill_without_opacity_stays_opaque() {
    assert_eq!(shape_alpha(2, None), None);
}

#[test]
fn texture_fill_full_opacity_stays_none() {
    assert_eq!(shape_alpha(2, Some(0x0001_0000)), None);
}

#[test]
fn background_picture_opacity_unchanged() {
    let bg = [(prop::FILL_TYPE, 3), (prop::FILL_BLIP, 1), (prop::FILL_BOOLS, FILLED), (prop::FILL_OPACITY, 0x8000)];
    let p = import(&bg, &[(prop::FILL_BOOLS, FILLED)]);
    match &p.slides[0].background {
        Some(Background::Fill { fill: Fill::Picture(pf), .. }) => assert_eq!(pf.alpha, None),
        other => panic!("slide background is not a picture: {other:?}"),
    }
}
