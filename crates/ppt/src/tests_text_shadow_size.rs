//! .ppt legacy text shadows ([MS-PPT] 2.9.13 fontStyle bit 4) are soft and scale with the font
//! size. Measured on PowerPoint's PDF export (288 dpi, median edge profiles): the shadow edge sits
//! 0.72 pt right and down at 18 pt, 0.84 pt at 24 pt and 1.1-1.25 pt at 36 pt, for light and dark
//! text alike, with a 10-90% edge ramp of about 0.04 x size. Fits: offset per axis
//! 0.29 + 0.024 x size (dist = offset x sqrt 2 at 45 degrees) and blur 0.031215 x size (the
//! renderer's sigma is blur / 2). Dark text's shadow is black at 54/255 (202 over white).
#![allow(clippy::unwrap_used)]

use deckcraft_model::{ColorRef, Rgba};

use super::{MASTER_ID, anchor, drawing, fsp, slide_atom, solid_background, streams_with_master, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::text::tests::pf_bytes;

/// A CF exception: fontStyle with the shadow bit, typeface 0, `size` pt, explicit sRGB colour.
fn cf(rgb: [u8; 3], size: u16) -> Vec<u8> {
    let mut v = (0x0007_0010u32).to_le_bytes().to_vec();
    v.extend_from_slice(&0x0010u16.to_le_bytes());
    v.extend_from_slice(&0u16.to_le_bytes());
    v.extend_from_slice(&size.to_le_bytes());
    v.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 0xFE]);
    v
}

/// One text box with a single shadowed run "Shadow" in the colour `rgb` at `size` pt.
fn shadow_of(rgb: [u8; 3], size: u16) -> deckcraft_model::style::Shadow {
    let mut style = vec![];
    style.extend_from_slice(&7u32.to_le_bytes());
    style.extend_from_slice(&0u16.to_le_bytes());
    style.extend_from_slice(&pf_bytes(0, false));
    style.extend_from_slice(&7u32.to_le_bytes());
    style.extend_from_slice(&cf(rgb, size));
    let shape = container(
        rt::SP_CONTAINER,
        0,
        &[fsp(202, 2049, 0xA00), anchor(400, 500, 5260, 1200), text_box(4, "Shadow", &[atom(rt::STYLE_TEXT_PROP, 0, &style)])],
    );
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let master = container(rt::MAIN_MASTER, 0, &[slide_atom(1, 0, 0), drawing(Some(solid_background(0x00FF_FFFF)), &[])]);
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, master, slide, &[]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    let p = crate::import(&bytes).unwrap();
    let run = p.slides[0].shapes[0].text.as_ref().unwrap().paragraphs[0].runs[0].clone();
    run.props.shadow.expect("the run is shadowed")
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.06
}

/// (size pt, dist pt, blur pt) from the fits above.
const SIZES: [(u16, f64, f64); 4] = [(18, 1.021, 0.562), (24, 1.225, 0.749), (28, 1.360, 0.874), (36, 1.632, 1.124)];

#[test]
fn dark_text_shadow_grows_with_the_font_size() {
    for (size, dist, blur) in SIZES {
        let s = shadow_of([0x00, 0x00, 0x00], size);
        assert!(close(s.dist, dist), "{size} pt: dist {} (want {dist})", s.dist);
        assert!(close(s.blur, blur), "{size} pt: blur {} (want {blur})", s.blur);
        assert!((s.dir - 45.0).abs() < 1e-6 && !s.inner, "{size} pt: {s:?}");
    }
}

#[test]
fn light_text_shadow_has_the_same_geometry() {
    for (size, dist, blur) in SIZES {
        let s = shadow_of([0xFF, 0xFF, 0x00], size);
        assert!(close(s.dist, dist), "{size} pt: dist {} (want {dist})", s.dist);
        assert!(close(s.blur, blur), "{size} pt: blur {} (want {blur})", s.blur);
        assert_eq!(s.color, ColorRef::rgb(Rgba::BLACK), "{size} pt: light text keeps an opaque black shadow");
    }
}

#[test]
fn dark_text_shadow_is_black_at_54() {
    assert_eq!(shadow_of([0x80, 0x00, 0x00], 24).color, ColorRef::rgb(Rgba::rgba(0, 0, 0, 54)));
}
