//! .ppt text shadow: `TextCFException.fontStyle` bit 4 ([MS-PPT] 2.9.13). PowerPoint draws it as a
//! soft black copy of the glyphs whose offset and blur grow with the font size.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{ColorRef, Rgba};

use super::{MASTER_ID, anchor, drawing, fsp, slide_atom, streams_with_slide, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::text::tests::pf_bytes;

/// A CF exception with fontStyle (only the shadow bit may be set), typeface 0, size and RGB colour.
fn cf(shadow: bool, size: u16) -> Vec<u8> {
    let mut v = (0x0007_0010u32).to_le_bytes().to_vec();
    v.extend_from_slice(&(if shadow { 0x0010u16 } else { 0 }).to_le_bytes());
    v.extend_from_slice(&0u16.to_le_bytes());
    v.extend_from_slice(&size.to_le_bytes());
    v.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0xFE]);
    v
}

/// One text box, "Shadow" then " flat" with the given shadow bits.
fn import(first: bool, second: bool) -> deckcraft_model::Presentation {
    let mut style = vec![];
    style.extend_from_slice(&12u32.to_le_bytes());
    style.extend_from_slice(&0u16.to_le_bytes());
    style.extend_from_slice(&pf_bytes(0, false));
    for (n, s) in [(6u32, first), (6, second)] {
        style.extend_from_slice(&n.to_le_bytes());
        style.extend_from_slice(&cf(s, 28));
    }
    let shape = container(
        rt::SP_CONTAINER,
        0,
        &[fsp(202, 2049, 0xA00), anchor(400, 500, 5260, 1200), text_box(4, "Shadow flat", &[atom(rt::STYLE_TEXT_PROP, 0, &style)])],
    );
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn runs(p: &deckcraft_model::Presentation) -> Vec<deckcraft_model::text::Run> {
    p.slides[0].shapes[0].text.as_ref().unwrap().paragraphs[0].runs.clone()
}

#[test]
fn shadowed_run_gets_a_soft_black_outer_shadow() {
    let r = runs(&import(true, false));
    let s = r[0].props.shadow.as_ref().expect("first run has a shadow");
    assert!(!s.inner);
    assert_eq!(s.color, ColorRef::rgb(Rgba::BLACK));
    assert!((s.dir - 45.0).abs() < 1e-6, "dir {}", s.dir);
    // 28 pt run: offset 0.29 + 0.024 x 28 pt per axis (dist 1.360 pt), blur 0.031215 x 28 = 0.874 pt.
    assert!((s.dist - 1.360).abs() < 0.06, "dist {}", s.dist);
    assert!((s.blur - 0.874).abs() < 0.06, "blur {}", s.blur);
}

#[test]
fn unshadowed_run_has_no_shadow() {
    let r = runs(&import(true, false));
    assert!(r.len() >= 2, "{r:?}");
    assert_eq!(r.last().unwrap().props.shadow, None);
}

#[test]
fn no_shadow_bits_no_shadow() {
    let r = runs(&import(false, false));
    assert!(r.iter().all(|r| r.props.shadow.is_none()));
}
