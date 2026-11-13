//! Pattern-filled lines (`lineType` 0x01C4 = 1, [MS-ODRAW] 2.3.8.2): the `lineFillBlip` (0x01C5) is an
//! 8 x 8 one-bit DIB whose index 0 pixels take `lineColor` and index 1 pixels `lineBackColor` (0x01C2,
//! default white), as for pattern fills. PowerPoint draws such lines as patterned (dotted) strokes
//! (measured on its PDF of old .ppt templates whose background grid lines are pattern lines).
#![allow(clippy::unwrap_used)]

use deckcraft_model::style::PatternFill;
use deckcraft_model::{ColorRef, Fill, Presentation, Rgba};

use super::{MASTER_ID, anchor, drawing, fsp, slide_atom, streams_with_slide};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const LINE_BACK_COLOR: u16 = 0x01C2;
const LINE_TYPE: u16 = 0x01C4;
const LINE_FILL_BLIP: u16 = 0x01C5;
/// fLine = 1 with fUsefLine = 1 ([MS-ODRAW] 2.3.8.38).
const LINED: u32 = 0x0008_0008;
/// #CFDBFD as OfficeArtCOLORREF (0x00BBGGRR).
const GRID_BLUE: u32 = 0x00FD_DBCF;
/// fBid | fComplex on a property id.
const COMPLEX: u16 = 0xC000;
/// OfficeArtCOLORREF values (0x00BBGGRR).
const RED: u32 = 0x0000_00FF;
const BLUE: u32 = 0x00FF_0000;

/// A packed 8 x 8 1-bpp DIB with palette [white, black]; `fg_top_down` has one byte per row from
/// the top, MSB = leftmost pixel, set bit = a pixel that takes `fillColor` (palette index 0).
fn dib(fg_top_down: [u8; 8]) -> Vec<u8> {
    let mut b = vec![];
    for v in [40u32, 8, 8] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&1u16.to_le_bytes()); // planes
    b.extend_from_slice(&1u16.to_le_bytes()); // bit count
    for v in [0u32, 32, 2953, 2953, 2, 2] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0x00]); // palette: white, black
    // Rows bottom-up, 4 bytes each; fillColor pixels are index 0, so the bits are inverted.
    for row in fg_top_down.iter().rev() {
        b.extend_from_slice(&[!row, 0, 0, 0]);
    }
    b
}

/// An OfficeArtBlipDIB record (0xF01F, instance 0x7A8): 16-byte UID, tag byte, then the DIB.
fn blip_dib(fg_top_down: [u8; 8]) -> Vec<u8> {
    let mut d = vec![0x5A; 16];
    d.push(0xFF);
    d.extend_from_slice(&dib(fg_top_down));
    atom(0xF01F, 0x7A8, &d)
}

/// An FOPT with `entries` (id, op) then the `complex` bytes.
fn fopt_cx(entries: &[(u16, u32)], complex: &[u8]) -> Vec<u8> {
    let mut b = vec![];
    for (id, op) in entries {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&op.to_le_bytes());
    }
    b.extend_from_slice(complex);
    atom(rt::FOPT, u16::try_from(entries.len()).unwrap(), &b)
}

/// One rectangle whose line has `entries` (id, value) FOPT entries; `bits` is an inline lineFillBlip.
fn import(entries: &[(u16, u32)], bits: Option<[u8; 8]>) -> Presentation {
    let mut entries = entries.to_vec();
    let complex = bits.map(blip_dib).unwrap_or_default();
    if bits.is_some() {
        entries.push((LINE_FILL_BLIP | COMPLEX, u32::try_from(complex.len()).unwrap()));
    }
    entries.push((prop::LINE_BOOLS, LINED));
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), fopt_cx(&entries, &complex), anchor(800, 800, 4000, 2400)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn line_fill(p: &Presentation) -> Fill {
    let shape = p.slides[0].shapes.first().expect("the shape imports");
    shape.line.as_ref().expect("shape line").fill.clone().expect("line fill")
}

fn rgb(r: u8, g: u8, b: u8) -> ColorRef {
    ColorRef::rgb(Rgba::rgb(r, g, b))
}

fn pattern(preset: &str, fg: ColorRef, bg: ColorRef) -> Fill {
    Fill::Pattern(PatternFill { preset: preset.into(), fg, bg })
}

#[test]
fn line_pattern_checker_keeps_its_pattern() {
    let mask = [0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55];
    let p = import(&[(prop::LINE_COLOR, GRID_BLUE), (LINE_BACK_COLOR, 0x00FF_FFFF), (LINE_TYPE, 1)], Some(mask));
    let (preset, swap) = crate::pattern::preset(mask);
    let (fg, bg) = (rgb(0xCF, 0xDB, 0xFD), rgb(0xFF, 0xFF, 0xFF));
    let expected = if swap { pattern(preset, bg, fg) } else { pattern(preset, fg, bg) };
    assert_eq!(line_fill(&p), expected);
}

#[test]
fn line_pattern_back_colour_defaults_to_white() {
    let p = import(&[(prop::LINE_COLOR, RED), (LINE_TYPE, 1)], Some([0x88, 0x44, 0x22, 0x11, 0x88, 0x44, 0x22, 0x11]));
    assert_eq!(line_fill(&p), pattern("ltDnDiag", rgb(0xFF, 0, 0), rgb(0xFF, 0xFF, 0xFF)));
}

#[test]
fn line_pattern_without_bitmap_stays_solid() {
    let p = import(&[(prop::LINE_COLOR, RED), (LINE_TYPE, 1)], None);
    assert_eq!(line_fill(&p), Fill::solid(rgb(0xFF, 0, 0)));
}

#[test]
fn line_without_line_type_stays_solid() {
    let p = import(&[(prop::LINE_COLOR, RED), (LINE_BACK_COLOR, BLUE)], Some([0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55]));
    assert_eq!(line_fill(&p), Fill::solid(rgb(0xFF, 0, 0)));
}
