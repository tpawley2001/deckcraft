//! Line colours of stored .ppt text boxes (`msosptTextBox`, 202) that turn their line on but store
//! no `lineColor` (0x01C0, [MS-ODRAW] 2.3.8.1).
//!
//! PowerPoint draws such a box's outline in the property's default value, black, as it does for a
//! stored straight line, whatever line colour the drawing defaults give newly drawn shapes.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{ColorRef, Fill, Presentation, Rgba, Shape};

use super::{MASTER_ID, anchor, fopt, fsp, slide_atom, streams_with_dgg};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const TEXT_BOX: u16 = 202;
/// fLine = 1 with fUsefLine = 1 ([MS-ODRAW] 2.3.8.38).
const LINED: u32 = 0x0008_0008;
/// fLine = 0 with fUsefLine = 1.
const UNLINED: u32 = 0x0008_0000;
/// The drawing defaults' line colour: #336699 (OfficeArtCOLORREF is 0x00BBGGRR).
const DEFAULT_BLUE: u32 = 0x0099_6633;
/// Colour-scheme index 1 ("text and lines").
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
fn text_box_line_without_colour_is_black() {
    let p = import(TEXT_BOX, &[(prop::LINE_BOOLS, LINED)], &[(prop::LINE_COLOR, DEFAULT_BLUE), (prop::LINE_BOOLS, LINED)]);
    assert_eq!(line_fill(only_shape(&p)), solid(0, 0, 0));
}

#[test]
fn text_box_line_ignores_scheme_lines_default() {
    // Guard (the test deck's scheme 1 is black): as in the real decks the box fills itself with scheme 1
    // and stores no lineColor, the drawing defaults say scheme 1 for lines. Black, own width kept.
    let own = [(prop::FILL_COLOR, SCHEME_LINES), (prop::LINE_BOOLS, LINED), (prop::LINE_WIDTH, 25400)];
    let p = import(TEXT_BOX, &own, &[(prop::LINE_COLOR, SCHEME_LINES), (prop::LINE_BOOLS, LINED)]);
    let s = only_shape(&p);
    assert_eq!(line_fill(s), solid(0, 0, 0));
    assert!((s.line.as_ref().unwrap().width.unwrap() - 2.0).abs() < 1e-6, "own width kept: {:?}", s.line);
}

#[test]
fn text_box_own_line_colour_wins() {
    let own = [(prop::LINE_COLOR, RED), (prop::LINE_BOOLS, LINED)];
    let p = import(TEXT_BOX, &own, &[(prop::LINE_COLOR, DEFAULT_BLUE), (prop::LINE_BOOLS, LINED)]);
    assert_eq!(line_fill(only_shape(&p)), solid(0xFF, 0, 0));
}

#[test]
fn text_box_with_line_off_has_no_line_colour() {
    let p = import(TEXT_BOX, &[(prop::LINE_BOOLS, UNLINED)], &[(prop::LINE_COLOR, DEFAULT_BLUE), (prop::LINE_BOOLS, LINED)]);
    assert!(matches!(line_fill(only_shape(&p)), None | Some(Fill::None)), "no visible line: {:?}", only_shape(&p).line);
}
