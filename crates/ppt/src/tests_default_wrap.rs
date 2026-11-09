//! Shapes and the drawing defaults' `WrapText` (0x0085, `MSOWRAPMODE`, [MS-ODRAW] 2.3.21.4).
//!
//! The default shape properties in the `OfficeArtDggContainer` are the ones a newly drawn shape gets.
//! Many files store `WrapText = 2` (`msowrapNone`) there. PowerPoint still wraps the text of an existing
//! shape or text box that stores no `WrapText` of its own (measured: a 582 pt wide rectangle with such a
//! default wraps its 28 pt paragraph inside the shape); only a shape's own `WrapText = 2` turns wrapping off.
#![allow(clippy::unwrap_used)]

use deckcraft_model::Presentation;

use super::{MASTER_ID, anchor, fopt, fsp, placeholder, slide_atom, streams_with_dgg, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const RECT: u16 = 1;
const TEXT_BOX: u16 = 202;
const BODY: u8 = 0x0E;
const NO_WRAP: &[(u16, u32)] = &[(prop::WRAP_TEXT, 2)];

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
    kids.push(anchor(1440, 624, 5280, 3656));
    kids.extend(ph.map(placeholder));
    kids.push(text_box(text_type, text, &[]));
    container(rt::SP_CONTAINER, 0, &kids)
}

fn wrap_of(p: &Presentation, text: &str) -> Option<bool> {
    let s = p.slides[0]
        .shapes
        .iter()
        .find(|s| s.text.as_ref().is_some_and(|t| t.text() == text))
        .unwrap_or_else(|| panic!("no shape with text {text:?}"));
    s.text.as_ref().unwrap().body.wrap
}

#[test]
fn shapes_without_their_own_wrap_mode_ignore_the_defaults_no_wrap() {
    let p =
        import(&[shape(2050, RECT, None, 4, "rect", &[(prop::FILL_COLOR, 0x0066_0000)]), shape(2051, TEXT_BOX, None, 4, "box", &[])], Some(NO_WRAP));
    assert_eq!(wrap_of(&p, "rect"), Some(true));
    assert_eq!(wrap_of(&p, "box"), Some(true));
}

#[test]
fn a_shapes_own_no_wrap_still_wins() {
    let p = import(&[shape(2050, RECT, None, 4, "rect", NO_WRAP), shape(2051, TEXT_BOX, None, 4, "box", NO_WRAP)], None);
    assert_eq!(wrap_of(&p, "rect"), Some(false));
    assert_eq!(wrap_of(&p, "box"), Some(false));
}

#[test]
fn a_shapes_own_square_wrap_beats_the_default() {
    let p = import(&[shape(2050, TEXT_BOX, None, 4, "box", &[(prop::WRAP_TEXT, 0)])], Some(NO_WRAP));
    assert_eq!(wrap_of(&p, "box"), Some(true));
}

#[test]
fn without_drawing_defaults_shapes_wrap() {
    let p = import(&[shape(2050, RECT, None, 4, "rect", &[])], None);
    assert_eq!(wrap_of(&p, "rect"), Some(true));
}

#[test]
fn placeholders_keep_wrapping() {
    let p = import(&[shape(2050, RECT, Some(BODY), 1, "body", &[])], Some(NO_WRAP));
    assert_eq!(wrap_of(&p, "body"), Some(true));
}
