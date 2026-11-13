//! A .ppt run whose CF turns the legacy text shadow OFF (`TextCFException.fontStyle` mask has the
//! shadow bit, bit 4 clear; [MS-PPT] 2.9.13) must not inherit a master style's text shadow:
//! PowerPoint draws it flat. A run with no shadow mask bit still inherits.
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::RunProps;

use super::{MASTER_ID, anchor, drawing, fsp, slide_atom, streams_with_slide, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::text::tests::pf_bytes;

/// CF exception: Some(on) = shadow mask bit with fontStyle bit 4 = on; None = no shadow mask
/// (no fontStyle field). Typeface 0, size 28, RGB colour.
fn cf(shadow: Option<bool>) -> Vec<u8> {
    let mut v = (if shadow.is_some() { 0x0007_0010u32 } else { 0x0007_0000 }).to_le_bytes().to_vec();
    if let Some(on) = shadow {
        v.extend_from_slice(&(if on { 0x0010u16 } else { 0 }).to_le_bytes());
    }
    v.extend_from_slice(&0u16.to_le_bytes());
    v.extend_from_slice(&28u16.to_le_bytes());
    v.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0xFE]);
    v
}

/// One text box "Plain" whose single run has the given shadow CF; its run props.
fn run(shadow: Option<bool>) -> RunProps {
    let mut style = vec![];
    style.extend_from_slice(&6u32.to_le_bytes());
    style.extend_from_slice(&0u16.to_le_bytes());
    style.extend_from_slice(&pf_bytes(0, false));
    style.extend_from_slice(&6u32.to_le_bytes());
    style.extend_from_slice(&cf(shadow));
    let shape = container(
        rt::SP_CONTAINER,
        0,
        &[fsp(202, 2049, 0xA00), anchor(400, 500, 5260, 1200), text_box(4, "Plain", &[atom(rt::STYLE_TEXT_PROP, 0, &style)])],
    );
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    let p = crate::import(&bytes).unwrap();
    p.slides[0].shapes[0].text.as_ref().unwrap().paragraphs[0].runs[0].props.clone()
}

/// A master-style run with a grey outer shadow (distinct from the legacy black one).
fn shadowed_parent() -> RunProps {
    RunProps {
        shadow: Some(deckcraft_model::style::Shadow {
            color: deckcraft_model::ColorRef::rgb(deckcraft_model::Rgba::rgb(0x80, 0x80, 0x80)),
            blur: 4.0,
            dist: 5.0,
            dir: 90.0,
            inner: false,
            sx: 1.0,
            sy: 1.0,
            kx: 0.0,
            ky: 0.0,
            align: String::new(),
            rotate_with_shape: false,
        }),
        ..Default::default()
    }
}

#[test]
fn explicit_shadow_off_blocks_the_masters_shadow() {
    let mut own = run(Some(false));
    own.inherit(&shadowed_parent());
    assert_eq!(own.shadow, None, "shadow explicitly off must not inherit: {own:?}");
}

#[test]
fn no_shadow_mask_still_inherits() {
    let mut own = run(None);
    own.inherit(&shadowed_parent());
    assert_eq!(own.shadow, shadowed_parent().shadow);
}

#[test]
fn explicit_shadow_on_keeps_its_own_shadow() {
    let mut own = run(Some(true));
    own.inherit(&shadowed_parent());
    let s = own.shadow.expect("own shadow");
    // 28 pt run: dist 1.360 pt, blur 0.874 pt.
    assert!((s.blur - 0.874).abs() < 0.06 && (s.dist - 1.360).abs() < 0.06, "{s:?}");
}
