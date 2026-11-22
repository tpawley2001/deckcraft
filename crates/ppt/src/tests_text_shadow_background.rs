//! .ppt legacy text shadow colour versus the sheet background. Mid-tone text (Rec. 601 luma 0.52 up
//! to 0.60) casts PowerPoint's soft shadow (black at 54/255) when the slide's effective background
//! is a solid white fill, and an opaque black shadow on any other background (solid colour,
//! gradient, picture). Measured at 300 dpi on PowerPoint's PDF export of real decks: FF6600,
//! FF6633 and 729FC4 on solid white are soft; 00CCCC on solid 000099, 00CC99 on a tiled picture
//! and 95934B on a gradient are opaque black. Pure black is soft on every background; dark
//! non-black text is opaque off solid white. On solid white, text below luma 0.60 is soft.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{ColorRef, Rgba};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, slide_atom, solid_background, streams_with_master, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};
use crate::text::tests::{cf_bytes, pf_bytes};

const SOFT: Rgba = Rgba::rgba(0, 0, 0, 54);
/// OfficeArt colours are 0x00BBGGRR.
const WHITE: u32 = 0x00FF_FFFF;
const NAVY: u32 = 0x0099_0000;

fn cf(rgb: [u8; 3]) -> Vec<u8> {
    let mut v = (0x0007_0010u32).to_le_bytes().to_vec();
    v.extend_from_slice(&0x0010u16.to_le_bytes());
    v.extend_from_slice(&0u16.to_le_bytes());
    v.extend_from_slice(&28u16.to_le_bytes());
    v.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 0xFE]);
    v
}

/// A gradient (shade) background, white to light grey: not a solid fill.
fn gradient_background() -> Vec<u8> {
    container(
        rt::SP_CONTAINER,
        0,
        &[
            fsp(1, 1025, 0x400 | 0x800),
            fopt(&[(prop::FILL_TYPE, 7), (prop::FILL_COLOR, WHITE), (prop::FILL_BACK_COLOR, 0x00CC_CCCC), (prop::FILL_BOOLS, 0x0010_0010)]),
        ],
    )
}

fn master_on(background: Vec<u8>) -> Vec<u8> {
    let scheme: Vec<u8> = [0xFFFFFFu32, 0x000000, 0x808080, 0x000099, 0x00CC00, 0x0000FF, 0x00FF00, 0xFF0000]
        .iter()
        .flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8, 0])
        .collect();
    container(
        rt::MAIN_MASTER,
        0,
        &[
            slide_atom(1, 0, 0),
            atom(rt::COLOR_SCHEME, 1, &scheme),
            atom(rt::TEXT_MASTER_STYLE, 0, &[&1u16.to_le_bytes()[..], &pf_bytes(1, false), &cf_bytes(true, 0, 44, [0x11, 0x22, 0x33])].concat()),
            atom(rt::TEXT_MASTER_STYLE, 1, &[&1u16.to_le_bytes()[..], &pf_bytes(0, true), &cf_bytes(false, 0, 28, [0, 0, 0])].concat()),
            drawing(Some(background), &[]),
        ],
    )
}

/// The shadow colour of a shadowed 28 pt run in `rgb` on a slide of a master with
/// `master_bg`; `slide_bg` gives the slide its own background (it then does not follow the master's).
fn shadow_colour(rgb: [u8; 3], master_bg: Vec<u8>, slide_bg: Option<Vec<u8>>) -> ColorRef {
    let mut style = vec![];
    style.extend_from_slice(&7u32.to_le_bytes());
    style.extend_from_slice(&0u16.to_le_bytes());
    style.extend_from_slice(&pf_bytes(0, false));
    style.extend_from_slice(&7u32.to_le_bytes());
    style.extend_from_slice(&cf(rgb));
    let shape = container(
        rt::SP_CONTAINER,
        0,
        &[fsp(202, 2049, 0xA00), anchor(400, 500, 5260, 1200), text_box(4, "Shadow", &[atom(rt::STYLE_TEXT_PROP, 0, &style)])],
    );
    // SlideAtom flags: fMasterObjects 0x1, fMasterScheme 0x2, fMasterBackground 0x4.
    let flags = if slide_bg.is_some() { 0x3 } else { 0x7 };
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, flags), drawing(slide_bg, &[shape])]);
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, master_on(master_bg), slide, &[]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    let p = crate::import(&bytes).unwrap();
    let run = p.slides[0].shapes[0].text.as_ref().unwrap().paragraphs[0].runs[0].clone();
    run.props.shadow.expect("the run is shadowed").color
}

#[test]
fn mid_tone_text_on_a_white_master_background_is_soft() {
    for rgb in [[0xFF, 0x66, 0x00], [0xFF, 0x66, 0x33], [0x72, 0x9F, 0xC4]] {
        assert_eq!(shadow_colour(rgb, solid_background(WHITE), None), ColorRef::rgb(SOFT), "text {rgb:02X?}");
    }
}

#[test]
fn light_and_dark_text_on_white_keep_their_tone() {
    for rgb in [[0xFF, 0xFF, 0x00], [0xFF, 0xFF, 0xFF], [0x00, 0xE4, 0xFF]] {
        assert_eq!(shadow_colour(rgb, solid_background(WHITE), None), ColorRef::rgb(Rgba::BLACK), "text {rgb:02X?}");
    }
    assert_eq!(shadow_colour([0, 0, 0], solid_background(WHITE), None), ColorRef::rgb(SOFT));
}

#[test]
fn mid_tone_text_on_a_solid_colour_background_is_opaque_black() {
    for rgb in [[0x00, 0xCC, 0xCC], [0xFF, 0x66, 0x00], [0x72, 0x9F, 0xC4]] {
        assert_eq!(shadow_colour(rgb, solid_background(NAVY), None), ColorRef::rgb(Rgba::BLACK), "text {rgb:02X?}");
    }
    assert_eq!(shadow_colour([0, 0, 0], solid_background(NAVY), None), ColorRef::rgb(SOFT));
}

#[test]
fn mid_tone_text_on_a_gradient_background_is_opaque_black() {
    for rgb in [[0x95, 0x93, 0x4B], [0xFF, 0x66, 0x00]] {
        assert_eq!(shadow_colour(rgb, gradient_background(), None), ColorRef::rgb(Rgba::BLACK), "text {rgb:02X?}");
    }
}

#[test]
fn the_slides_own_background_decides() {
    let orange = [0xFF, 0x66, 0x00];
    assert_eq!(shadow_colour(orange, solid_background(NAVY), Some(solid_background(WHITE))), ColorRef::rgb(SOFT));
    assert_eq!(shadow_colour(orange, solid_background(WHITE), Some(solid_background(NAVY))), ColorRef::rgb(Rgba::BLACK));
}

// Dark but not pure-black text: PowerPoint draws an opaque black shadow unless the background is
// solid white (measured: 800000 on a parchment picture and on a texture, 00329C on a gradient box).
#[test]
fn dark_non_black_text_off_white_is_opaque_black() {
    for rgb in [[0x80, 0x00, 0x00], [0x00, 0x32, 0x9C]] {
        assert_eq!(shadow_colour(rgb, solid_background(NAVY), None), ColorRef::rgb(Rgba::BLACK), "text {rgb:02X?} on navy");
        assert_eq!(shadow_colour(rgb, gradient_background(), None), ColorRef::rgb(Rgba::BLACK), "text {rgb:02X?} on gradient");
    }
}

#[test]
fn pure_black_text_stays_soft_everywhere() {
    assert_eq!(shadow_colour([0, 0, 0], solid_background(NAVY), None), ColorRef::rgb(SOFT));
    assert_eq!(shadow_colour([0, 0, 0], gradient_background(), None), ColorRef::rgb(SOFT));
    assert_eq!(shadow_colour([0, 0, 0], solid_background(WHITE), None), ColorRef::rgb(SOFT));
}

#[test]
fn dark_text_on_white_stays_soft() {
    for rgb in [[0x80, 0x00, 0x00], [0x00, 0x32, 0x9C]] {
        assert_eq!(shadow_colour(rgb, solid_background(WHITE), None), ColorRef::rgb(SOFT), "text {rgb:02X?}");
    }
}
