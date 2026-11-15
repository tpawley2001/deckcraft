//! Linear (shaded) gradient fills of .ppt shapes and backgrounds ([MS-ODRAW] 2.3.7: fillType 7,
//! fillColor, fillBackColor, fillFocus 0x018C). The stop order was measured from PowerPoint's PDF
//! export of real decks (fillAngle 0, so position 0 is the top): focus 0 runs from the back colour
//! to the fill colour; 100 from the fill colour to the back colour; a positive focus between puts
//! the back colour at that point with the fill colour at both ends; a negative one the other way.
#![allow(clippy::unwrap_used)]

use deckcraft_model::Presentation;
use deckcraft_model::style::{Fill, GradientShape};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, slide_atom, streams_with_slide};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::container;

/// Colour as stored: bytes [r, g, b, 0].
const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    u32::from_le_bytes([r, g, b, 0])
}

fn import(focus: Option<i32>, fill: u32, back: u32) -> Presentation {
    let mut props = vec![(prop::FILL_BOOLS, 0x0010_0010), (prop::FILL_TYPE, 7), (prop::FILL_COLOR, fill), (prop::FILL_BACK_COLOR, back)];
    if let Some(f) = focus {
        props.push((prop::FILL_FOCUS, f as u32));
    }
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), fopt(&props), anchor(800, 800, 4000, 2400)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// (position, colour) of the only shape's gradient, plus its linear angle.
fn stops(focus: Option<i32>, fill: u32, back: u32) -> (Vec<(f64, String)>, f64) {
    let p = import(focus, fill, back);
    let scheme = p.masters[0].scheme();
    let shape = p.slides[0].shapes.iter().find(|s| s.fill.is_some()).expect("the rectangle imports with a fill");
    let Some(Fill::Gradient(g)) = &shape.fill else { panic!("not a gradient: {:?}", shape.fill) };
    let GradientShape::Linear { angle, .. } = g.shape else { panic!("not linear: {:?}", g.shape) };
    let list = g
        .stops
        .iter()
        .map(|s| {
            let c = s.color.resolve(&scheme, None);
            ((s.pos * 1000.0).round() / 1000.0, format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b))
        })
        .collect();
    (list, angle)
}

fn st(list: &[(f64, &str)]) -> Vec<(f64, String)> {
    list.iter().map(|(p, c)| (*p, (*c).to_string())).collect()
}

const TEAL: u32 = rgb(0x00, 0x6B, 0x61);
const BLACK: u32 = rgb(0, 0, 0);
const PURPLE: u32 = rgb(0x8C, 0x3D, 0x91);
const OLIVE: u32 = rgb(0x66, 0x66, 0x33);
const DARK_OLIVE: u32 = rgb(0x2F, 0x2F, 0x18);

/// Focus 0 (also the default when the property is absent): PowerPoint draws black at the top
/// (#000B05) and the teal fill colour at the bottom (#006B61).
#[test]
fn focus_zero_runs_from_back_to_fill() {
    for focus in [None, Some(0)] {
        let (s, angle) = stops(focus, TEAL, BLACK);
        assert_eq!(s, st(&[(0.0, "000000"), (1.0, "006b61")]), "focus {focus:?}");
        assert!((angle - 90.0).abs() < 1e-9, "fillAngle 0 stays top-to-bottom: {angle}");
    }
}

/// Focus 100: black fill at the top (#000107), purple back colour at the bottom (#87339D).
#[test]
fn focus_hundred_runs_from_fill_to_back() {
    let (s, _) = stops(Some(100), BLACK, PURPLE);
    assert_eq!(s, st(&[(0.0, "000000"), (1.0, "8c3d91")]));
}

/// Focus 50: the fill colour at both ends (PowerPoint's ends are #666632), the back colour mid-way.
#[test]
fn positive_focus_puts_the_back_colour_in_the_middle() {
    let (s, _) = stops(Some(50), OLIVE, DARK_OLIVE);
    assert_eq!(
        s,
        st(&[
            (0.0, "666633"),
            (0.063, "646432"),
            (0.125, "606030"),
            (0.188, "59592d"),
            (0.25, "505028"),
            (0.313, "464623"),
            (0.375, "3c3c1e"),
            (0.438, "33331a"),
            (0.5, "2f2f18"),
            (0.563, "33331a"),
            (0.625, "3c3c1e"),
            (0.688, "464623"),
            (0.75, "505028"),
            (0.813, "59592d"),
            (0.875, "606030"),
            (0.938, "646432"),
            (1.0, "666633"),
        ])
    );
}

/// Focus -50: the back colour at both ends, the fill colour mid-way; absent fillShadeType uses gamma-2.2 easing.
#[test]
fn negative_focus_puts_the_fill_colour_in_the_middle() {
    let (s, _) = stops(Some(-50), OLIVE, DARK_OLIVE);
    assert_eq!(
        s,
        st(&[
            (0.0, "2f2f18"),
            (0.063, "33331a"),
            (0.125, "3c3c1e"),
            (0.188, "464623"),
            (0.25, "505028"),
            (0.313, "59592d"),
            (0.375, "606030"),
            (0.438, "646432"),
            (0.5, "666633"),
            (0.563, "646432"),
            (0.625, "606030"),
            (0.688, "59592d"),
            (0.75, "505028"),
            (0.813, "464623"),
            (0.875, "3c3c1e"),
            (0.938, "33331a"),
            (1.0, "2f2f18"),
        ])
    );
}
