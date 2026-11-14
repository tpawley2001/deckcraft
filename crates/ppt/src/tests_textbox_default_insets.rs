//! Non-placeholder text boxes (`msosptTextBox`, shape type 202) and the drawing defaults' text insets
//! (`dxTextLeft`..`dyTextBottom`, 0x0081-0x0084, [MS-ODRAW] 2.3.21).
//!
//! PowerPoint draws a text box that stores no inset of its own with the property defaults (0.1 in left and
//! right, 0.05 in top and bottom), whatever insets the `OfficeArtDggContainer`'s default FOPT gives newly
//! drawn shapes. Rectangles and other autoshapes keep the drawing defaults' insets.
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::BodyProps;
use deckcraft_model::{Presentation, Shape};

use super::{MASTER_ID, anchor, fopt, fsp, slide_atom, streams_with_dgg, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const RECTANGLE: u16 = 1;
const TEXT_BOX: u16 = 202;
/// TextHeaderAtom text type "other" (a shape's own text).
const OTHER: u32 = 4;

fn import(shapes: &[Vec<u8>], defaults: &[(u16, u32)]) -> Presentation {
    let patriarch = container(rt::SP_CONTAINER, 0, &[atom(rt::FSPGR, 1, &[0; 16]), fsp(0, 1024, 0x5)]);
    let mut tree = vec![patriarch];
    tree.extend_from_slice(shapes);
    let drawing = container(rt::DRAWING, 0, &[container(rt::DG_CONTAINER, 0, &[container(rt::SPGR_CONTAINER, 0, &tree)])]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing]);
    let (cu, doc, pics) = streams_with_dgg(0xE391_C05F, slide, &[], &[], &[fopt(defaults)]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn shape(spid: u32, shape_type: u16, text: &str, own: &[(u16, u32)]) -> Vec<u8> {
    let mut kids = vec![fsp(shape_type, spid, 0xA00)];
    if !own.is_empty() {
        kids.push(fopt(own));
    }
    kids.push(anchor(960, 192, 5664, 4176));
    kids.push(text_box(OTHER, text, &[]));
    container(rt::SP_CONTAINER, 0, &kids)
}

fn body_of<'p>(p: &'p Presentation, text: &str) -> &'p BodyProps {
    let s: &Shape = p.slides[0]
        .shapes
        .iter()
        .find(|s| s.text.as_ref().is_some_and(|t| t.text() == text))
        .unwrap_or_else(|| panic!("no shape with text {text:?}"));
    &s.text.as_ref().unwrap().body
}

fn insets(b: &BodyProps) -> (Option<f64>, Option<f64>, Option<f64>, Option<f64>) {
    (b.inset_l, b.inset_t, b.inset_r, b.inset_b)
}

const ZERO: &[(u16, u32)] = &[(prop::TEXT_LEFT, 0), (prop::TEXT_TOP, 0), (prop::TEXT_RIGHT, 0), (prop::TEXT_BOTTOM, 0)];
const HALF: &[(u16, u32)] = &[(prop::TEXT_LEFT, 45720), (prop::TEXT_TOP, 45720), (prop::TEXT_RIGHT, 45720), (prop::TEXT_BOTTOM, 45720)];

#[test]
fn text_box_ignores_zero_drawing_default_insets() {
    let p = import(&[shape(2049, TEXT_BOX, "Interview projects", &[(prop::WRAP_TEXT, 0)])], ZERO);
    assert_eq!(insets(body_of(&p, "Interview projects")), (Some(7.2), Some(3.6), Some(7.2), Some(3.6)));
}

#[test]
fn text_box_ignores_half_drawing_default_insets() {
    let p = import(&[shape(2049, TEXT_BOX, "Caption", &[])], HALF);
    assert_eq!(insets(body_of(&p, "Caption")), (Some(7.2), Some(3.6), Some(7.2), Some(3.6)));
}

#[test]
fn text_box_own_insets_still_win() {
    let own = [(prop::TEXT_LEFT, 0), (prop::TEXT_RIGHT, 0), (prop::TEXT_TOP, 91440)];
    let p = import(&[shape(2049, TEXT_BOX, "Own", &own)], HALF);
    assert_eq!(insets(body_of(&p, "Own")), (Some(0.0), Some(7.2), Some(0.0), Some(3.6)));
}

#[test]
fn rectangle_keeps_drawing_default_insets() {
    let p = import(&[shape(2049, RECTANGLE, "Box", &[(prop::WRAP_TEXT, 0)])], HALF);
    assert_eq!(insets(body_of(&p, "Box")), (Some(3.6), Some(3.6), Some(3.6), Some(3.6)));
}
