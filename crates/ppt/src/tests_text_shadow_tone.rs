//! .ppt legacy text shadow colour ([MS-PPT] 2.9.13 fontStyle bit 4). PowerPoint draws the shadow of
//! light text as opaque black, but the shadow of dark text as black at 25% opacity: on a white slide
//! it shows as C0C0C0 grey (measured at 300 dpi on PowerPoint's PDF export of real decks: text
//! 000000, 800000, 000078, FF0000, 3366FF, 00CC00 and F06100 all cast a C0C0C0/BFBFBF shadow on
//! white; FFFFFF, FFFF00, 00FFFF and FF6600 cast black). The split is the text colour's Rec. 601
//! luma (0.299 R + 0.587 G + 0.114 B, 0..1): below 0.52 is dark (F06100 = 0.505 dark, FF6600 =
//! 0.534 light).
#![allow(clippy::unwrap_used)]

use deckcraft_model::{ColorRef, Rgba};

use super::{MASTER_ID, anchor, drawing, fsp, slide_atom, streams_with_slide, text_box};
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
fn shadow_of(rgb: [u8; 3]) -> deckcraft_model::style::Shadow {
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
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    let p = crate::import(&bytes).unwrap();
    let run = p.slides[0].shapes[0].text.as_ref().unwrap().paragraphs[0].runs[0].clone();
    run.props.shadow.expect("the run is shadowed")
}

/// Black at 25% opacity: 64/255 alpha (0.251; 255 x (1 - 0.251) = 191 = BF over white).
const SOFT: Rgba = Rgba::rgba(0, 0, 0, 64);

#[test]
fn light_text_keeps_an_opaque_black_shadow() {
    for rgb in [[0xFF, 0xFF, 0xFF], [0xFF, 0xFF, 0x00], [0x00, 0xFF, 0xFF], [0xFF, 0x66, 0x00]] {
        assert_eq!(shadow_of(rgb).color, ColorRef::rgb(Rgba::BLACK), "text {rgb:02X?}");
    }
}

#[test]
fn dark_text_casts_a_quarter_black_shadow() {
    for rgb in [[0x00, 0x00, 0x00], [0x80, 0x00, 0x00], [0xFF, 0x00, 0x00], [0x33, 0x66, 0xFF], [0x00, 0xCC, 0x00], [0xF0, 0x61, 0x00]] {
        assert_eq!(shadow_of(rgb).color, ColorRef::rgb(SOFT), "text {rgb:02X?}");
    }
}

#[test]
fn dark_text_shadow_sits_closer() {
    let s = shadow_of([0x00, 0x00, 0x00]);
    assert!(!s.inner);
    assert!(s.blur.abs() < 1e-9, "blur {}", s.blur);
    assert!((s.dir - 45.0).abs() < 1e-6, "dir {}", s.dir);
    // Measured about 1.3 pt right and 1.4 pt down on PowerPoint's PDF export: distance 1.9 pt.
    assert!((s.dist - 1.9).abs() < 0.05, "dist {}", s.dist);
}

#[test]
fn light_text_shadow_keeps_its_distance() {
    for rgb in [[0xFF, 0xFF, 0xFF], [0xFF, 0xFF, 0x00]] {
        let s = shadow_of(rgb);
        assert_eq!(s.color, ColorRef::rgb(Rgba::BLACK), "text {rgb:02X?}");
        assert!((s.dist - 2.74).abs() < 0.05, "text {rgb:02X?} dist {}", s.dist);
        assert!(s.blur.abs() < 1e-9 && (s.dir - 45.0).abs() < 1e-6, "text {rgb:02X?} {s:?}");
    }
}
