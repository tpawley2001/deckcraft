//! Pictures: Blip Boolean Properties (0x013F: `fPictureGray`, `fPictureBiLevel`) and
//! `pictureTransparent` (0x0107) of [MS-ODRAW] 2.3.23 become the picture's colour adjustments.
#![allow(clippy::unwrap_used)]

use deckcraft_model::style::PictureAdjust;
use deckcraft_model::{Presentation, Rgba, ShapeKind};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, slide_atom, streams_with_slide};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::container;

const PICTURE_TRANSPARENT: u16 = 0x0107;
const BLIP_BOOLS: u16 = 0x013F;
/// fUsefPictureGray | fPictureGray.
const GRAY: u32 = (1 << 18) | (1 << 2);
/// fUsefPictureBiLevel | fPictureBiLevel.
const BILEVEL: u32 = (1 << 17) | (1 << 1);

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

#[test]
fn plain_picture_has_no_colour_mode() {
    let a = adjust(&[]);
    assert!(!a.grayscale);
    assert_eq!(a.bilevel, None);
    assert_eq!(a.clear_color, None);
}

#[test]
fn grayscale_picture() {
    let a = adjust(&[(BLIP_BOOLS, GRAY)]);
    assert!(a.grayscale);
    assert_eq!(a.bilevel, None);
    // The value bit without its use bit means nothing.
    assert!(!adjust(&[(BLIP_BOOLS, 1 << 2)]).grayscale);
}

#[test]
fn black_and_white_picture() {
    let a = adjust(&[(BLIP_BOOLS, BILEVEL)]);
    assert_eq!(a.bilevel, Some(0.5));
    assert!(!a.grayscale);
    // Both set: black and white wins.
    let both = adjust(&[(BLIP_BOOLS, BILEVEL | GRAY)]);
    assert_eq!(both.bilevel, Some(0.5));
    assert!(!both.grayscale);
}

#[test]
fn transparent_colour_picture() {
    // OfficeArtCOLORREF 0x000000FF: red 0xFF, green 0, blue 0.
    let a = adjust(&[(PICTURE_TRANSPARENT, 0x0000_00FF)]);
    assert_eq!(a.clear_color, Some(Rgba::rgb(0xFF, 0, 0)));
    // 0x00FFFFFF: white.
    assert_eq!(adjust(&[(PICTURE_TRANSPARENT, 0x00FF_FFFF)]).clear_color, Some(Rgba::rgb(0xFF, 0xFF, 0xFF)));
}

#[test]
fn modes_combine_with_transparency() {
    let a = adjust(&[(BLIP_BOOLS, GRAY), (PICTURE_TRANSPARENT, 0x0000_FF00)]);
    assert!(a.grayscale);
    assert_eq!(a.clear_color, Some(Rgba::rgb(0, 0xFF, 0)));
}
