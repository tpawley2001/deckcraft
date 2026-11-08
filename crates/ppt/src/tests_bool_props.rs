//! OfficeArt boolean property sets ([MS-ODRAW] 2.3.7.43 fill, 2.3.8.38 line) are inherited bit by bit:
//! a bit the shape leaves unspecified (its `fUse*` bit clear) comes from what the shape inherits.
//! PowerPoint stores most .ppt slide placeholders with fill/line booleans that only set an unrelated
//! bit (0x00010000), and draws them with no fill and no border.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{Fill, Line};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, placeholder, slide_atom, streams_with_slide, text_box};
use crate::doc::rt;
use crate::draw::{Props, prop};
use crate::record::build::container;

fn import(shapes: &[Vec<u8>]) -> deckcraft_model::Presentation {
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, shapes)]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// A title placeholder (PlaceholderEnum 0x0D) with the given fill/line properties.
fn title(props: &[(u16, u32)]) -> Vec<u8> {
    container(rt::SP_CONTAINER, 0, &[fsp(1, 2049, 0xA00), fopt(props), anchor(400, 500, 5260, 1200), placeholder(0x0D), text_box(0, "Title", &[])])
}

/// A plain rectangle (not a placeholder, not a text box).
fn rect(props: &[(u16, u32)]) -> Vec<u8> {
    container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), fopt(props), anchor(1600, 800, 2400, 2400)])
}

#[test]
fn boolean_sets_merge_by_fuse_bit() {
    let mut own = Props::default();
    own.set(prop::FILL_BOOLS, 0x0001_0001); // only fNoFillHitTest specified
    let mut other = Props::default();
    other.set(prop::FILL_BOOLS, 0x0010_0000); // fFilled specified: false
    own.inherit(&other);
    assert_eq!(own.get(prop::FILL_BOOLS), Some(0x0011_0001));
    assert_eq!(own.flag(prop::FILL_BOOLS, 4), Some(false));
}

#[test]
fn own_specified_bits_win() {
    let mut own = Props::default();
    own.set(prop::LINE_BOOLS, 0x0008_0008); // fLine specified: true
    let mut other = Props::default();
    other.set(prop::LINE_BOOLS, 0x0009_0001); // fLine false, fNoLineDrawDash true
    own.inherit(&other);
    assert_eq!(own.get(prop::LINE_BOOLS), Some(0x0009_0009));
}

#[test]
fn non_boolean_properties_keep_their_own_value() {
    let mut own = Props::default();
    own.set(prop::FILL_COLOR, 0x0011_2233);
    let mut other = Props::default();
    other.set(prop::FILL_COLOR, 0x0044_5566);
    own.inherit(&other);
    assert_eq!(own.get(prop::FILL_COLOR), Some(0x0011_2233));
}

#[test]
fn placeholder_with_unspecified_fill_and_line_draws_neither() {
    let p = import(&[title(&[(prop::FILL_BOOLS, 0x0001_0000), (prop::LINE_BOOLS, 0x0001_0000)])]);
    let s = &p.slides[0].shapes[0];
    assert_eq!(s.fill, Some(Fill::None));
    assert_eq!(s.line, Some(Line::none()));
}

#[test]
fn placeholder_with_explicit_fill_keeps_it() {
    let p = import(&[title(&[(prop::FILL_COLOR, 0x0000_00FF), (prop::FILL_BOOLS, 0x0010_0010), (prop::LINE_BOOLS, 0x0008_0008)])]);
    let s = &p.slides[0].shapes[0];
    assert!(matches!(s.fill, Some(Fill::Solid { .. })), "{:?}", s.fill);
    assert_ne!(s.line, Some(Line::none()));
}

#[test]
fn plain_shape_with_unspecified_fill_is_still_filled() {
    let p = import(&[rect(&[(prop::FILL_BOOLS, 0x0001_0000), (prop::LINE_BOOLS, 0x0001_0000)])]);
    let s = &p.slides[0].shapes[0];
    assert!(matches!(s.fill, Some(Fill::Solid { .. })), "{:?}", s.fill);
    assert_ne!(s.line, Some(Line::none()));
}
