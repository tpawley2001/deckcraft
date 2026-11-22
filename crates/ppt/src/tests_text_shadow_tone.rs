//! .ppt legacy text shadow colour ([MS-PPT] 2.9.13 fontStyle bit 4). On a solid white slide PowerPoint
//! draws the shadow of dark text as translucent black: it shows as light grey (measured at 300 dpi
//! on PowerPoint's PDF export of real decks: text
//! 000000, 800000, 000078, FF0000, 3366FF, 00CC00 and F06100 all cast a C0C0C0/BFBFBF shadow on
//! white; FFFFFF, FFFF00, 00FFFF and FF6600 cast black). The split is the text colour's Rec. 601
//! luma (0.299 R + 0.587 G + 0.114 B, 0..1): below 0.52 is dark (F06100 = 0.505 dark, FF6600 =
//! 0.534 light). Off solid white, only pure black is soft; non-black text is opaque.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{ColorRef, Rgba};

use super::{MASTER_ID, anchor, drawing, fsp, slide_atom, solid_background, streams_with_master, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::text::tests::pf_bytes;

/// A CF exception: fontStyle with the shadow bit, typeface 0, 28 pt, explicit sRGB colour.
fn cf(rgb: [u8; 3]) -> Vec<u8> {
    let mut v = (0x0007_0010u32).to_le_bytes().to_vec();
    v.extend_from_slice(&0x0010u16.to_le_bytes());
    v.extend_from_slice(&0u16.to_le_bytes());
    v.extend_from_slice(&28u16.to_le_bytes());
    v.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 0xFE]);
    v
}

/// One text box with a single shadowed run "Shadow" in the colour `rgb`.
fn shadow_of(rgb: [u8; 3], white_background: bool) -> deckcraft_model::style::Shadow {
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
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let background = if white_background { 0x00FF_FFFF } else { 0x0000_00FF };
    let master = container(rt::MAIN_MASTER, 0, &[slide_atom(1, 0, 0), drawing(Some(solid_background(background)), &[])]);
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, master, slide, &[]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    let p = crate::import(&bytes).unwrap();
    let run = p.slides[0].shapes[0].text.as_ref().unwrap().paragraphs[0].runs[0].clone();
    run.props.shadow.expect("the run is shadowed")
}

/// Black at 54/255 alpha: PowerPoint's plateau under a thick dark underline is 202/255 over white.
const SOFT: Rgba = Rgba::rgba(0, 0, 0, 54);

#[test]
fn light_text_keeps_an_opaque_black_shadow() {
    for rgb in [[0xFF, 0xFF, 0xFF], [0xFF, 0xFF, 0x00], [0x00, 0xFF, 0xFF], [0xFF, 0x66, 0x00]] {
        assert_eq!(shadow_of(rgb, false).color, ColorRef::rgb(Rgba::BLACK), "text {rgb:02X?}");
    }
}

#[test]
fn dark_text_casts_a_quarter_black_shadow() {
    for rgb in [[0x00, 0x00, 0x00], [0x80, 0x00, 0x00], [0xFF, 0x00, 0x00], [0x33, 0x66, 0xFF], [0x00, 0xCC, 0x00], [0xF0, 0x61, 0x00]] {
        assert_eq!(shadow_of(rgb, true).color, ColorRef::rgb(SOFT), "text {rgb:02X?}");
    }
}

#[test]
fn dark_text_shadow_sits_closer() {
    let s = shadow_of([0x00, 0x00, 0x00], true);
    assert!(!s.inner);
    assert!((s.dir - 45.0).abs() < 1e-6, "dir {}", s.dir);
    // The run is 28 pt: offset 0.29 + 0.024 x 28 pt per axis (dist 1.360 pt), blur 0.031215 x 28.
    assert!((s.dist - 1.360).abs() < 0.06, "dist {}", s.dist);
    assert!((s.blur - 0.874).abs() < 0.06, "blur {}", s.blur);
}

#[test]
fn light_text_shadow_keeps_its_distance() {
    for rgb in [[0xFF, 0xFF, 0xFF], [0xFF, 0xFF, 0x00]] {
        let s = shadow_of(rgb, false);
        assert_eq!(s.color, ColorRef::rgb(Rgba::BLACK), "text {rgb:02X?}");
        // Same geometry as dark text at 28 pt: dist 1.360 pt, blur 0.874 pt.
        assert!((s.dist - 1.360).abs() < 0.06, "text {rgb:02X?} dist {}", s.dist);
        assert!((s.blur - 0.874).abs() < 0.06 && (s.dir - 45.0).abs() < 1e-6, "text {rgb:02X?} {s:?}");
    }
}
