//! Multi-colour linear gradient fills of .ppt shapes and backgrounds: the stops stored in
//! `fillShadeColors` (0x0197, [MS-ODRAW] IMsoArray of {OfficeArtCOLORREF, FixedPoint position}).
//! Measured from PowerPoint's PDF export of a real deck (fillType 7, fillAngle 0, fillFocus 100):
//! PowerPoint draws exactly the stored stops, positions as stored, position 0 at the top. Other
//! focus values and missing or damaged arrays keep the two-colour gradient.
#![allow(clippy::unwrap_used)]

use deckcraft_model::Presentation;
use deckcraft_model::style::{Fill, GradientShape};

use super::{MASTER_ID, anchor, drawing, fsp, slide_atom, streams_with_slide};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

/// Colour as stored: bytes [r, g, b, 0].
const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    u32::from_le_bytes([r, g, b, 0])
}

const FILL_SHADE_COLORS: u16 = 0x0197;
/// fComplex: the entry's op is the byte length of data stored after the entries.
const COMPLEX: u16 = 0x8000;

/// An IMsoArray of (colour, 16.16 position) pairs with its 6-byte header.
fn shade_array(stops: &[(u32, u32)]) -> Vec<u8> {
    let n = u16::try_from(stops.len()).unwrap();
    let mut b = [n.to_le_bytes(), n.to_le_bytes(), 8u16.to_le_bytes()].concat();
    for (c, p) in stops {
        b.extend_from_slice(&c.to_le_bytes());
        b.extend_from_slice(&p.to_le_bytes());
    }
    b
}

/// An FOPT atom with simple entries plus, when given, a complex fillShadeColors entry.
fn fopt_with_shades(simple: &[(u16, u32)], shades: Option<&[u8]>) -> Vec<u8> {
    let mut b = vec![];
    let mut count = simple.len();
    for (id, op) in simple {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&op.to_le_bytes());
    }
    if let Some(data) = shades {
        b.extend_from_slice(&(FILL_SHADE_COLORS | COMPLEX).to_le_bytes());
        b.extend_from_slice(&u32::try_from(data.len()).unwrap().to_le_bytes());
        b.extend_from_slice(data);
        count += 1;
    }
    atom(rt::FOPT, u16::try_from(count).unwrap(), &b)
}

fn import(focus: u32, fill: u32, back: u32, shades: Option<&[u8]>) -> Presentation {
    let props = [(prop::FILL_BOOLS, 0x0010_0010), (prop::FILL_TYPE, 7), (prop::FILL_COLOR, fill), (prop::FILL_BACK_COLOR, back), (prop::FILL_FOCUS, focus)];
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), fopt_with_shades(&props, shades), anchor(800, 800, 4000, 2400)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// (position rounded to 3 places, rrggbb) of the only shape's linear gradient.
fn stops(focus: u32, fill: u32, back: u32, shades: Option<&[u8]>) -> Vec<(f64, String)> {
    let p = import(focus, fill, back, shades);
    let scheme = p.masters[0].scheme();
    let shape = p.slides[0].shapes.iter().find(|s| s.fill.is_some()).expect("the rectangle imports with a fill");
    let Some(Fill::Gradient(g)) = &shape.fill else { panic!("not a gradient: {:?}", shape.fill) };
    assert!(matches!(g.shape, GradientShape::Linear { .. }), "not linear: {:?}", g.shape);
    g.stops
        .iter()
        .map(|s| {
            let c = s.color.resolve(&scheme, None);
            ((s.pos * 1000.0).round() / 1000.0, format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b))
        })
        .collect()
}

fn st(list: &[(f64, &str)]) -> Vec<(f64, String)> {
    list.iter().map(|(p, c)| (*p, (*c).to_string())).collect()
}

const BLACK: u32 = rgb(0, 0, 0);
const PURPLE: u32 = rgb(0x8C, 0x3D, 0x91);

/// The real deck's five stops: 0, 0.4 (26214/65536), 0.7 (45875), 0.88 (57672), 1.0 (65536).
fn deck_stops() -> Vec<u8> {
    shade_array(&[
        (BLACK, 0),
        (rgb(0x0A, 0x12, 0x8C), 26214),
        (rgb(0x18, 0x1C, 0xC7), 45875),
        (rgb(0x70, 0x05, 0xD4), 57672),
        (PURPLE, 65536),
    ])
}

/// Focus 100 with fillShadeColors: PowerPoint draws every stored stop, top to bottom.
#[test]
fn shade_colors_become_the_gradient_stops() {
    let arr = deck_stops();
    assert_eq!(
        stops(100, BLACK, PURPLE, Some(&arr)),
        st(&[(0.0, "000000"), (0.4, "0a128c"), (0.7, "181cc7"), (0.88, "7005d4"), (1.0, "8c3d91")])
    );
}

/// Without the array the two-colour rule is unchanged (focus 100: fill at the top, back at the bottom).
#[test]
fn no_shade_colors_keeps_two_colours() {
    assert_eq!(stops(100, BLACK, PURPLE, None), st(&[(0.0, "000000"), (1.0, "8c3d91")]));
}

/// A one-entry array is not a gradient: the two-colour rule applies.
#[test]
fn single_entry_array_is_ignored() {
    let arr = shade_array(&[(rgb(0x0A, 0x12, 0x8C), 26214)]);
    assert_eq!(stops(100, BLACK, PURPLE, Some(&arr)), st(&[(0.0, "000000"), (1.0, "8c3d91")]));
}

/// An array whose header claims more entries than its bytes hold keeps the whole ones and never panics.
#[test]
fn truncated_array_does_not_panic() {
    let mut arr = deck_stops();
    arr.truncate(6 + 8 * 2 + 3);
    let s = stops(100, BLACK, PURPLE, Some(&arr));
    assert!(!s.is_empty());
}
