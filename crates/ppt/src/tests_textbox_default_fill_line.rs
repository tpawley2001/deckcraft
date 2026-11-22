//! Fill and line defaults of stored, non-placeholder .ppt text boxes.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{ColorRef, Fill, Presentation, Rgba, Shape};

use super::{MASTER_ID, anchor, fopt, fsp, placeholder, slide_atom, streams_with_dgg, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const TEXT_BOX: u16 = 202;
const OTHER: u32 = 4;
const FILLED: u32 = 0x0010_0010;
const UNFILLED: u32 = 0x0010_0000;
const UNLINED: u32 = 0x0008_0000;
const PALE_BLUE: u32 = 0x00ff_eccc;
const RED: u32 = 0x0000_00ff;

fn import(own: &[(u16, u32)], defaults: &[(u16, u32)], is_placeholder: bool) -> Presentation {
    let patriarch = container(rt::SP_CONTAINER, 0, &[atom(rt::FSPGR, 1, &[0; 16]), fsp(0, 1024, 0x5)]);
    let mut kids = vec![fsp(TEXT_BOX, 2050, 0xA00), fopt(own), anchor(800, 800, 1280, 1520), text_box(OTHER, "Text", &[])];
    if is_placeholder {
        kids.push(placeholder(1));
    }
    let shape = container(rt::SP_CONTAINER, 0, &kids);
    let drawing = container(rt::DRAWING, 0, &[container(rt::DG_CONTAINER, 0, &[container(rt::SPGR_CONTAINER, 0, &[patriarch, shape])])]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing]);
    let (cu, doc, pics) = streams_with_dgg(0xE391_C05F, slide, &[], &[], &[fopt(defaults)]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn only_shape(p: &Presentation) -> &Shape {
    &p.slides[0].shapes[0]
}

fn solid(r: u8, g: u8, b: u8) -> Fill {
    Fill::solid(ColorRef::rgb(Rgba::rgb(r, g, b)))
}

fn assert_props(own: &[(u16, u32)], expected_fill: Option<Fill>, expected_line: Option<Fill>) {
    let p = import(own, &[], false);
    let s = only_shape(&p);
    assert_eq!(s.fill, expected_fill);
    assert_eq!(s.line.as_ref().and_then(|line| line.fill.clone()), expected_line);
}

#[test]
fn explicit_off_flags_turn_fill_and_line_off() {
    let p = import(&[(prop::FILL_BOOLS, UNFILLED), (prop::LINE_BOOLS, UNLINED)], &[], false);
    let s = only_shape(&p);
    assert!(matches!(s.fill, None | Some(Fill::None)));
    assert!(matches!(s.line.as_ref().and_then(|line| line.fill.as_ref()), None | Some(Fill::None)));
}

#[test]
fn missing_flags_use_white_fill_and_black_line() {
    assert_props(&[], Some(solid(255, 255, 255)), Some(solid(0, 0, 0)));
}

#[test]
fn fill_colour_without_flags_keeps_white_default_line() {
    assert_props(&[(prop::FILL_COLOR, PALE_BLUE)], Some(solid(0xcc, 0xec, 0xff)), Some(solid(0, 0, 0)));
}

#[test]
fn fill_and_line_colours_without_flags_are_used() {
    assert_props(&[(prop::FILL_COLOR, PALE_BLUE), (prop::LINE_COLOR, RED)], Some(solid(0xcc, 0xec, 0xff)), Some(solid(255, 0, 0)));
}

#[test]
fn drawing_default_off_flags_apply_when_shape_has_no_flags() {
    let p = import(&[], &[(prop::FILL_BOOLS, UNFILLED), (prop::LINE_BOOLS, UNLINED)], false);
    let s = only_shape(&p);
    assert!(matches!(s.fill, None | Some(Fill::None)));
    assert!(matches!(s.line.as_ref().and_then(|line| line.fill.as_ref()), None | Some(Fill::None)));
}

#[test]
fn own_fill_on_flag_overrides_property_defaults() {
    assert_props(&[(prop::FILL_BOOLS, FILLED)], Some(solid(255, 255, 255)), Some(solid(0, 0, 0)));
}

#[test]
fn placeholder_without_flags_remains_unfilled_and_unlined() {
    let p = import(&[], &[], true);
    let s = only_shape(&p);
    assert!(matches!(s.fill, None | Some(Fill::None)));
    assert!(matches!(s.line.as_ref().and_then(|line| line.fill.as_ref()), None | Some(Fill::None)));
}
