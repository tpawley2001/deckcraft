//! A picture fill (fillType 3) with `fillDztype` 8 (fixed aspect, enlarge: [MS-ODRAW] MSODZTYPE) keeps the
//! picture's aspect ratio and is scaled up to cover the shape box, placed by the fill origins; real files store
//! both fill origins as about -0.5 (left/top aligned), as measured against PowerPoint's rendering. Without a size
//! type the picture still stretches into the box.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{Fill, Presentation, style::PictureMode};

use super::{MASTER_ID, anchor, drawing, fsp, slide_atom, streams_with_slide};
use crate::doc::rt;
use crate::record::build::{atom, container};

const FILLED: u32 = 0x0012_0012;
const FILL_TYPE: u16 = 0x0180;
const FILL_BLIP: u16 = 0x0186;
const FILL_DZTYPE: u16 = 0x0195;
const FILL_ORIGIN_X: u16 = 0x0198;
const FILL_ORIGIN_Y: u16 = 0x0199;
const FILL_SHAPE_ORIGIN_X: u16 = 0x019A;
const FILL_SHAPE_ORIGIN_Y: u16 = 0x019B;
const FILL_BOOLS: u16 = 0x01BF;
/// fBid | fComplex on a property id.
const COMPLEX: u16 = 0xC000;
/// -0.49998 in signed 16.16, as real files store it.
const MINUS_HALF: u32 = 0xFFFF_8001;
/// A valid 40 x 100 px RGB PNG.
const PNG_40X100: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x28, 0x00, 0x00, 0x00, 0x64,
    0x08, 0x02, 0x00, 0x00, 0x00, 0x7B, 0x06, 0xE5, 0x2D, 0x00, 0x00, 0x00, 0x47, 0x49, 0x44, 0x41, 0x54, 0x78, 0xDA, 0xED, 0xCD, 0x31, 0x0D, 0x00,
    0x00, 0x08, 0x03, 0xB0, 0xC9, 0x99, 0x7F, 0x15, 0xC8, 0xC2, 0x05, 0x3C, 0x4D, 0xFA, 0x37, 0xD3, 0xBE, 0x88, 0x58, 0x2C, 0x16, 0x8B, 0xC5, 0x62,
    0xB1, 0x58, 0x2C, 0x16, 0x8B, 0xC5, 0x62, 0xB1, 0x58, 0x2C, 0x16, 0x8B, 0xC5, 0x62, 0xB1, 0x58, 0x2C, 0x16, 0x8B, 0xC5, 0x62, 0xB1, 0x58, 0x2C,
    0x16, 0x8B, 0xC5, 0x62, 0xB1, 0x58, 0x2C, 0x16, 0x8B, 0xC5, 0xB7, 0x16, 0x2D, 0x71, 0x18, 0x00, 0xBD, 0x23, 0x4C, 0xD2, 0x00, 0x00, 0x00, 0x00,
    0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

fn blip_png(file: &[u8]) -> Vec<u8> {
    let mut d = vec![0x5A; 16];
    d.push(0xFF);
    d.extend_from_slice(file);
    atom(0xF01E, 0x6E0, &d)
}

fn fopt_cx(entries: &[(u16, u32)], complex: &[u8]) -> Vec<u8> {
    let mut b = vec![];
    for (id, op) in entries {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&op.to_le_bytes());
    }
    b.extend_from_slice(complex);
    atom(rt::FOPT, u16::try_from(entries.len()).unwrap(), &b)
}

/// A rectangle (type 1) at anchor (t, l, r, b) in master units, picture-filled with the 40 x 100 PNG.
fn import(t: i16, l: i16, r: i16, b: i16, dztype: Option<u32>) -> Presentation {
    let blip = blip_png(PNG_40X100);
    let mut e = vec![(FILL_TYPE, 3), (FILL_BLIP | COMPLEX, u32::try_from(blip.len()).unwrap())];
    if let Some(dz) = dztype {
        e.extend([
            (FILL_DZTYPE, dz),
            (FILL_ORIGIN_X, MINUS_HALF),
            (FILL_ORIGIN_Y, MINUS_HALF),
            (FILL_SHAPE_ORIGIN_X, MINUS_HALF),
            (FILL_SHAPE_ORIGIN_Y, MINUS_HALF),
        ]);
    }
    e.push((FILL_BOOLS, FILLED));
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), fopt_cx(&e, &blip), anchor(t, l, r, b)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn fill_rect(p: &Presentation) -> [f64; 4] {
    let f = p.slides[0].shapes.first().expect("the shape imports").fill.clone().expect("shape fill");
    let Fill::Picture(pf) = f else { panic!("expected a picture fill, got {f:?}") };
    let PictureMode::Stretch { fill_rect } = pf.mode else { panic!("expected a stretch picture mode, got {:?}", pf.mode) };
    fill_rect
}

fn assert_rect(got: [f64; 4], want: [f64; 4]) {
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-3, "fill_rect {got:?}, want {want:?}");
    }
}

#[test]
fn enlarge_tall_shape_scales_to_height_left_aligned() {
    // Shape 288 x 1152 (aspect 0.25), picture 40 x 100 (aspect 0.4): scale to the height, the picture is
    // 1.6 shape widths wide and runs 0.6 past the right edge.
    assert_rect(fill_rect(&import(0, 0, 288, 1152, Some(8))), [0.0, 0.0, -0.6, 0.0]);
}

#[test]
fn enlarge_square_shape_scales_to_width_top_aligned() {
    // Shape 1152 x 1152, picture 40 x 100: scale to the width, the picture is 2.5 shape heights tall.
    assert_rect(fill_rect(&import(0, 0, 1152, 1152, Some(8))), [0.0, 0.0, 0.0, -1.5]);
}

#[test]
fn no_size_type_still_stretches() {
    assert_rect(fill_rect(&import(0, 0, 288, 1152, None)), [0.0; 4]);
}
