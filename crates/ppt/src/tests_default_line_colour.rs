//! Line colours of stored .ppt straight lines (`msosptLine`, 20) that store no `lineColor`
//! (0x01C0, [MS-ODRAW] 2.3.8.1).
//!
//! The default shape properties in the `OfficeArtDggContainer` are the ones a newly drawn shape gets.
//! PowerPoint draws a stored straight line that has no `lineColor` of its own (or from its master
//! shape) in that property's default value, black, whatever line colour the drawing defaults give
//! newly drawn shapes. The same holds for every other stored non-placeholder shape (autoshapes,
//! picture frames), whether the defaults hold an RGB colour or a colour-scheme index (measured on
//! PowerPoint's PDF exports).
#![allow(clippy::unwrap_used)]

use deckcraft_model::{ColorRef, Fill, Presentation, Rgba, Shape};

use super::{MASTER_ID, anchor, fopt, fsp, slide_atom, streams_with_dgg};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const LINE: u16 = 20;
const RECTANGLE: u16 = 1;
const ELLIPSE: u16 = 3;
/// `msosptPictureFrame`.
const PICTURE_FRAME: u16 = 75;
/// fLine = 1 with fUsefLine = 1 ([MS-ODRAW] 2.3.8.38).
const LINED: u32 = 0x0008_0008;
/// The drawing defaults' line colour: #336699 (OfficeArtCOLORREF is 0x00BBGGRR).
const DEFAULT_BLUE: u32 = 0x0099_6633;
/// Colour-scheme index 1 ("text and lines"), what PowerPoint 2000-2003 writes in the defaults.
const SCHEME_LINES: u32 = 0x0800_0001;
/// Red, #FF0000.
const RED: u32 = 0x0000_00FF;

/// One slide holding one shape of `shape_type` (spid 2050) with its own FOPT `own`, under drawing
/// defaults `defaults`.
fn import(shape_type: u16, own: &[(u16, u32)], defaults: &[(u16, u32)]) -> Presentation {
    let patriarch = container(rt::SP_CONTAINER, 0, &[atom(rt::FSPGR, 1, &[0; 16]), fsp(0, 1024, 0x5)]);
    let mut kids = vec![fsp(shape_type, 2050, 0xA00)];
    if !own.is_empty() {
        kids.push(fopt(own));
    }
    kids.push(anchor(800, 800, 1280, 1520));
    let shape = container(rt::SP_CONTAINER, 0, &kids);
    let drawing = container(rt::DRAWING, 0, &[container(rt::DG_CONTAINER, 0, &[container(rt::SPGR_CONTAINER, 0, &[patriarch, shape])])]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing]);
    let (cu, doc, pics) = streams_with_dgg(0xE391_C05F, slide, &[], &[], &[fopt(defaults)]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn only_shape(p: &Presentation) -> &Shape {
    assert_eq!(p.slides[0].shapes.len(), 1, "one shape on the slide");
    &p.slides[0].shapes[0]
}

fn line_fill(s: &Shape) -> Option<Fill> {
    s.line.as_ref().and_then(|l| l.fill.clone())
}

fn solid(r: u8, g: u8, b: u8) -> Option<Fill> {
    Some(Fill::solid(ColorRef::rgb(Rgba::rgb(r, g, b))))
}

#[test]
fn default_line_colour_line_without_colour_is_black() {
    let p = import(LINE, &[(prop::LINE_BOOLS, LINED)], &[(prop::LINE_COLOR, DEFAULT_BLUE), (prop::LINE_BOOLS, LINED)]);
    assert_eq!(line_fill(only_shape(&p)), solid(0, 0, 0));
}

#[test]
fn default_line_colour_line_own_colour_wins() {
    let own = [(prop::LINE_COLOR, RED), (prop::LINE_BOOLS, LINED)];
    let p = import(LINE, &own, &[(prop::LINE_COLOR, DEFAULT_BLUE), (prop::LINE_BOOLS, LINED)]);
    assert_eq!(line_fill(only_shape(&p)), solid(0xFF, 0, 0));
}

#[test]
fn default_line_colour_scheme_default_is_not_used_for_a_line() {
    // As measured: own width 2pt and no colour, defaults say scheme "text and lines".
    let own = [(prop::LINE_WIDTH, 25400)];
    let p = import(LINE, &own, &[(prop::LINE_COLOR, SCHEME_LINES), (prop::LINE_WIDTH, 38100), (prop::LINE_BOOLS, LINED)]);
    let s = only_shape(&p);
    assert_eq!(line_fill(s), solid(0, 0, 0));
    assert!((s.line.as_ref().unwrap().width.unwrap() - 2.0).abs() < 1e-6, "own width kept: {:?}", s.line);
}

#[test]
fn default_line_colour_rectangle_without_colour_is_black() {
    let p = import(RECTANGLE, &[(prop::LINE_BOOLS, LINED)], &[(prop::LINE_COLOR, DEFAULT_BLUE), (prop::LINE_BOOLS, LINED)]);
    assert_eq!(line_fill(only_shape(&p)), solid(0, 0, 0));
}

#[test]
fn default_line_colour_ellipse_ignores_an_rgb_default() {
    let p = import(ELLIPSE, &[(prop::LINE_BOOLS, LINED)], &[(prop::LINE_COLOR, DEFAULT_BLUE), (prop::LINE_BOOLS, LINED)]);
    assert_eq!(line_fill(only_shape(&p)), solid(0, 0, 0));
}

#[test]
fn default_line_colour_picture_frame_ignores_an_rgb_default() {
    let p = import(PICTURE_FRAME, &[(prop::LINE_BOOLS, LINED)], &[(prop::LINE_COLOR, RED), (prop::LINE_BOOLS, LINED)]);
    assert_eq!(line_fill(only_shape(&p)), solid(0, 0, 0));
}

#[test]
fn default_line_colour_rectangle_own_colour_wins() {
    let own = [(prop::LINE_COLOR, RED), (prop::LINE_BOOLS, LINED)];
    let p = import(RECTANGLE, &own, &[(prop::LINE_COLOR, DEFAULT_BLUE), (prop::LINE_BOOLS, LINED)]);
    assert_eq!(line_fill(only_shape(&p)), solid(0xFF, 0, 0));
}
