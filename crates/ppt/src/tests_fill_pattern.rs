//! Pattern fills (`fillType` 1, [MS-ODRAW] 2.3.7.1): the `fillBlip` is an 8 x 8 one-bit DIB whose
//! palette index 0 pixels take `fillColor` and index 1 pixels `fillBackColor` (measured from
//! PowerPoint's PDF of a real deck); they import as DrawingML preset patterns
//! ([ECMA-376] 20.1.10.51).
#![allow(clippy::unwrap_used)]

use deckcraft_model::style::PatternFill;
use deckcraft_model::{ColorRef, Fill, Presentation, Rgba};

use super::{MASTER_ID, anchor, drawing, fsp, slide_atom, streams_with_slide};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const FILLED: u32 = 0x0012_0012;
/// fBid | fComplex on a property id.
const COMPLEX: u16 = 0xC000;
/// OfficeArtCOLORREF values (0x00BBGGRR).
const CYAN: u32 = 0x00FF_FF00;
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

/// One rectangle with a pattern fill: `colours` are extra (id, value) FOPT entries; `bits` is the
/// pattern (inline fillBlip) or `None` for no fillBlip.
fn import(colours: &[(u16, u32)], bits: Option<[u8; 8]>) -> Presentation {
    let mut entries = vec![(prop::FILL_TYPE, 1)];
    entries.extend_from_slice(colours);
    let complex = bits.map(blip_dib).unwrap_or_default();
    if bits.is_some() {
        entries.push((prop::FILL_BLIP | COMPLEX, u32::try_from(complex.len()).unwrap()));
    }
    entries.push((prop::FILL_BOOLS, FILLED));
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), fopt_cx(&entries, &complex), anchor(800, 800, 4000, 2400)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn fill(p: &Presentation) -> Fill {
    p.slides[0].shapes.first().expect("the shape imports").fill.clone().expect("shape fill")
}

fn rgb(r: u8, g: u8, b: u8) -> ColorRef {
    ColorRef::rgb(Rgba::rgb(r, g, b))
}

fn pattern(preset: &str, fg: ColorRef, bg: ColorRef) -> Fill {
    Fill::Pattern(PatternFill { preset: preset.into(), fg, bg })
}

#[test]
fn fill_pattern_real_deck_dots_are_pct10() {
    let p = import(&[(prop::FILL_COLOR, CYAN)], Some([0x80, 0x00, 0x08, 0x00, 0x80, 0x00, 0x08, 0x00]));
    assert_eq!(fill(&p), pattern("pct10", rgb(0, 0xFF, 0xFF), rgb(0xFF, 0xFF, 0xFF)));
}

#[test]
fn fill_pattern_diagonal_with_back_colour() {
    let p = import(&[(prop::FILL_COLOR, RED), (prop::FILL_BACK_COLOR, BLUE)], Some([0x88, 0x44, 0x22, 0x11, 0x88, 0x44, 0x22, 0x11]));
    assert_eq!(fill(&p), pattern("ltDnDiag", rgb(0xFF, 0, 0), rgb(0, 0, 0xFF)));
}

#[test]
fn fill_pattern_unknown_bitmap_takes_nearest_percent() {
    // 3 of 64 pixels (4.7%): no preset has this cell, pct5 is the nearest percentage.
    let p = import(&[(prop::FILL_COLOR, RED)], Some([0x40, 0x00, 0x00, 0x02, 0x00, 0x00, 0x10, 0x00]));
    assert_eq!(fill(&p), pattern("pct5", rgb(0xFF, 0, 0), rgb(0xFF, 0xFF, 0xFF)));
}

#[test]
fn fill_pattern_without_bitmap_stays_solid() {
    let p = import(&[(prop::FILL_COLOR, RED)], None);
    assert_eq!(fill(&p), Fill::solid(rgb(0xFF, 0, 0)));
}
