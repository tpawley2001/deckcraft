//! Placeholders and the drawing defaults' `WrapText` (0x0085, `MSOWRAPMODE`, [MS-ODRAW] 2.3.21).
//!
//! The default shape properties in the `OfficeArtDggContainer` are the ones a newly drawn shape gets.
//! Many files set `WrapText = 2` (none) there; PowerPoint still wraps slide placeholders that do not
//! store a `WrapText` of their own. Text boxes and other shapes keep inheriting the default.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{Presentation, Shape};

use super::{MASTER_ID, anchor, fopt, fsp, placeholder, slide_atom, streams_with_dgg, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const TITLE: u8 = 0x0D;
const BODY: u8 = 0x0E;

/// One slide holding `shapes`, with `defaults` (if any) as the drawing's default FOPT.
fn import(shapes: &[Vec<u8>], defaults: Option<&[(u16, u32)]>) -> Presentation {
    let patriarch = container(rt::SP_CONTAINER, 0, &[atom(rt::FSPGR, 1, &[0; 16]), fsp(0, 1024, 0x5)]);
    let mut tree = vec![patriarch];
    tree.extend_from_slice(shapes);
    let drawing = container(rt::DRAWING, 0, &[container(rt::DG_CONTAINER, 0, &[container(rt::SPGR_CONTAINER, 0, &tree)])]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing]);
    let dgg: Vec<Vec<u8>> = defaults.map(|d| vec![fopt(d)]).unwrap_or_default();
    let (cu, doc, pics) = streams_with_dgg(0xE391_C05F, slide, &[], &[], &dgg);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// A shape of `shape_type` with text of `text_type`; `ph` makes it a placeholder of that kind;
/// `own` is its own FOPT (none when empty).
fn shape(spid: u32, shape_type: u16, ph: Option<u8>, text_type: u32, text: &str, own: &[(u16, u32)]) -> Vec<u8> {
    let mut kids = vec![fsp(shape_type, spid, 0xA00)];
    if !own.is_empty() {
        kids.push(fopt(own));
    }
    kids.push(anchor(400, 500, 5260, 1200));
    kids.extend(ph.map(placeholder));
    kids.push(text_box(text_type, text, &[]));
    container(rt::SP_CONTAINER, 0, &kids)
}

fn wrap_of(p: &Presentation, text: &str) -> Option<bool> {
    let s: &Shape = p.slides[0]
        .shapes
        .iter()
        .find(|s| s.text.as_ref().is_some_and(|t| t.text() == text))
        .unwrap_or_else(|| panic!("no shape with text {text:?}"));
    s.text.as_ref().unwrap().body.wrap
}

const NO_WRAP: &[(u16, u32)] = &[(prop::WRAP_TEXT, 2)];

#[test]
fn placeholders_wrap_although_the_drawing_defaults_say_none() {
    let p = import(
        &[shape(2049, 1, Some(TITLE), 0, "Title", &[]), shape(2050, 1, Some(BODY), 1, "Body text", &[])],
        Some(NO_WRAP),
    );
    assert_eq!(wrap_of(&p, "Title"), Some(true));
    assert_eq!(wrap_of(&p, "Body text"), Some(true));
}

#[test]
fn a_placeholder_that_turns_wrapping_off_itself_does_not_wrap() {
    for default in [0u32, 2] {
        let p = import(&[shape(2049, 1, Some(TITLE), 0, "Title", NO_WRAP)], Some(&[(prop::WRAP_TEXT, default)]));
        assert_eq!(wrap_of(&p, "Title"), Some(false), "drawing default WrapText = {default}");
    }
}

#[test]
fn without_drawing_defaults_placeholders_wrap() {
    let p = import(&[shape(2050, 1, Some(BODY), 1, "Body text", &[])], None);
    assert_eq!(wrap_of(&p, "Body text"), Some(true));
}

#[test]
fn other_shapes_ignore_the_defaults_wrap_mode_too() {
    // D0209: the drawing defaults' wrap mode applies to newly drawn shapes only, not stored ones.
    let p = import(
        &[shape(2051, 1, None, 4, "Rectangle", &[]), shape(2052, 202, None, 4, "Text box", &[])],
        Some(NO_WRAP),
    );
    assert_eq!(wrap_of(&p, "Rectangle"), Some(true));
    assert_eq!(wrap_of(&p, "Text box"), Some(true));
}
