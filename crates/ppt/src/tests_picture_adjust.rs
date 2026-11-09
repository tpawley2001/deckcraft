//! Pictures: `pictureContrast` (0x0108, 16.16 fixed point) and `pictureBrightness` (0x0109, signed,
//! 32768 = full) of [MS-ODRAW] 2.3.23 become the picture's brightness and contrast (-1..1, as `a:lum`).
#![allow(clippy::unwrap_used)]

use deckcraft_model::style::PictureAdjust;
use deckcraft_model::{Presentation, ShapeKind};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, slide_atom, streams_with_slide};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::container;

const CONTRAST: u16 = 0x0108;
const BRIGHTNESS: u16 = 0x0109;
const BLIP_BOOLS: u16 = 0x013F;
/// fUsefPictureGray | fPictureGray.
const GRAY: u32 = (1 << 18) | (1 << 2);

fn import(extra: &[(u16, u32)]) -> Presentation {
    let mut props = vec![(prop::PIB, 1)];
    props.extend_from_slice(extra);
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(75, 2050, 0xA00), fopt(&props), anchor(800, 800, 4000, 2400)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn adjust(extra: &[(u16, u32)]) -> PictureAdjust {
    let p = import(extra);
    let s = p.slides[0].shapes.iter().find(|s| matches!(s.kind, ShapeKind::Picture { .. })).expect("the picture imports");
    let ShapeKind::Picture { fill } = &s.kind else { panic!("not a picture") };
    fill.adjust.clone()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-4
}

#[test]
fn absent_properties_leave_the_picture_unchanged() {
    let a = adjust(&[]);
    assert!(close(a.brightness, 0.0), "{}", a.brightness);
    assert!(close(a.contrast, 0.0), "{}", a.contrast);
}

#[test]
fn washout_is_brightness_70_contrast_minus_70() {
    let a = adjust(&[(CONTRAST, 0x4CCD), (BRIGHTNESS, 0x599A)]);
    assert!(close(a.brightness, 0.700_012), "{}", a.brightness);
    assert!(close(a.contrast, -0.699_997), "{}", a.contrast);
}

#[test]
fn contrast_table() {
    for (raw, want) in [(0x8000u32, -0.5), (0x1_0000, 0.0), (0x2_0000, 0.5), (0x4_0000, 0.75)] {
        let a = adjust(&[(CONTRAST, raw)]);
        assert!(close(a.contrast, want), "contrast {raw:#x}: got {} want {want}", a.contrast);
        assert!(close(a.brightness, 0.0));
    }
    let max = adjust(&[(CONTRAST, 0x7FFF_FFFF)]).contrast;
    assert!((0.9999..=1.0).contains(&max), "max contrast {max}");
}

#[test]
fn brightness_is_signed() {
    for (raw, want) in [(0x4000u32, 0.5), (0xFFFF_C000, -0.5)] {
        let a = adjust(&[(BRIGHTNESS, raw)]);
        assert!(close(a.brightness, want), "brightness {raw:#x}: got {} want {want}", a.brightness);
        assert!(close(a.contrast, 0.0));
    }
}

#[test]
fn grayscale_washout_keeps_both() {
    let a = adjust(&[(BLIP_BOOLS, GRAY), (CONTRAST, 0x4CCD), (BRIGHTNESS, 0x599A)]);
    assert!(a.grayscale);
    assert!(close(a.brightness, 0.700_012));
    assert!(close(a.contrast, -0.699_997));
}
