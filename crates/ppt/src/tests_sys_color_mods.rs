//! OfficeArtCOLORREF system indices with a colour modification ([MS-ODRAW] 2.2.2): byte 0 is the index
//! (0xF0 = the shape's fill colour), byte 1 the modification (1 = darken, 2 = lighten), byte 2 its
//! parameter. Expected colours were measured from PowerPoint's PDF export of real decks.
#![allow(clippy::unwrap_used)]

use deckcraft_model::Presentation;
use deckcraft_model::style::Fill;

use super::{MASTER_ID, anchor, drawing, fopt, fsp, slide_atom, streams_with_slide};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::container;

/// Colour as stored: bytes [r, g, b, 0].
const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    u32::from_le_bytes([r, g, b, 0])
}
/// System index 0xF0 (fill colour) with modification `op` and parameter `p`.
const fn fill_mod(op: u8, p: u8) -> u32 {
    u32::from_le_bytes([0xF0, op, p, 0x10])
}

fn import(extra: &[(u16, u32)]) -> Presentation {
    let mut props = vec![(prop::FILL_BOOLS, 0x0010_0010)];
    props.extend_from_slice(extra);
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), fopt(&props), anchor(800, 800, 4000, 2400)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn hex(c: deckcraft_color::Rgba) -> String {
    format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// The resolved stop colours of the only shape's linear gradient fill (fill type 7, focus 0: from
/// the back colour at the top to the fill colour at the bottom, as PowerPoint draws it).
fn gradient_stops(fill: u32, back: u32) -> Vec<String> {
    let p = import(&[(prop::FILL_TYPE, 7), (prop::FILL_COLOR, fill), (prop::FILL_BACK_COLOR, back)]);
    let scheme = p.masters[0].scheme();
    let shape = p.slides[0].shapes.iter().find(|s| s.fill.is_some()).expect("the rectangle imports with a fill");
    let Some(Fill::Gradient(g)) = &shape.fill else { panic!("not a gradient: {:?}", shape.fill) };
    g.stops.iter().map(|s| hex(s.color.resolve(&scheme, None))).collect()
}

#[test]
fn unmodified_index_is_the_fill_colour() {
    let stops = gradient_stops(rgb(0x00, 0x00, 0x99), fill_mod(0, 0));
    assert_eq!(stops, ["000099", "000099"]);
}

#[test]
fn darken_scales_the_fill_colour() {
    // Navy master background: PowerPoint draws #000058 -> #000099.
    let stops = gradient_stops(rgb(0x00, 0x00, 0x99), fill_mod(1, 147));
    assert_eq!(stops, ["000058", "000099"]);
}

#[test]
fn lighten_zero_is_white() {
    let stops = gradient_stops(rgb(0x66, 0x99, 0xFF), fill_mod(2, 0));
    assert_eq!(stops, ["ffffff", "6699ff"]);
}

#[test]
fn lighten_partial() {
    let stops = gradient_stops(rgb(0x00, 0x66, 0x66), fill_mod(2, 162));
    assert_eq!(stops, ["5d9e9e", "006666"]);
}

#[test]
fn line_colour_can_darken_the_fill_colour() {
    let p = import(&[
        (prop::FILL_COLOR, rgb(0x66, 0x99, 0xFF)),
        (prop::LINE_BOOLS, 0x0008_0008),
        (prop::LINE_COLOR, fill_mod(1, 128)),
    ]);
    let scheme = p.masters[0].scheme();
    let shape = p.slides[0].shapes.iter().find(|s| s.line.is_some()).expect("the rectangle imports with a line");
    let line = shape.line.as_ref().unwrap();
    let Some(Fill::Solid { color: c }) = &line.fill else { panic!("line is not solid: {:?}", line.fill) };
    // round(102*128/255)=51, round(153*128/255)=77, round(255*128/255)=128
    assert_eq!(hex(c.resolve(&scheme, None)), "334d80");
}
