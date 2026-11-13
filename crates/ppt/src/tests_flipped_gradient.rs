//! A `.ppt` shape stored with fFlipH / fFlipV ([MS-ODRAW] 2.2.40 OfficeArtFSP) keeps its linear
//! gradient fill ([MS-ODRAW] 2.3.7: fillType 7, fillAngle 0x018B) unflipped on the slide: PowerPoint
//! draws a flipV master band whose gradient runs 0x000072 -> 0x0000CC top to bottom (fillAngle 0)
//! dark at the top and light at the bottom, exactly as the same shape without the flip (measured from
//! PowerPoint's PDF export of corpus deck 4bbcd98c3f, slide 10: RGB blue 115 at 5 pt, 196 at 110 pt
//! of a 141 pt band). DrawingML flips a `rotWithShape="1"` gradient with its shape, so the import has
//! to compensate. These tests compare the colour drawn at an edge of the flipped shape with the same
//! edge of the unflipped one, whichever way the import compensates (angle, stops or rotWithShape). (P02-492)
#![allow(clippy::unwrap_used)]

use deckcraft_model::style::{Fill, GradientShape};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, slide_atom, streams_with_slide};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::container;

/// `OfficeArtFSP` flags: fHaveAnchor | fHaveSpt, then fFlipH and fFlipV.
const BASE: u32 = 0xA00;
const FLIP_H: u32 = 0x40;
const FLIP_V: u32 = 0x80;

/// The colour (as debug text) a rectangle with a linear gradient (fillAngle `angle` degrees) and
/// the flip bits `flips` draws at the edge in on-slide direction `edge` (unit vector, y down).
fn edge_colour(angle: i32, flips: u32, edge: (f64, f64)) -> String {
    let props = vec![
        (prop::FILL_BOOLS, 0x0010_0010),
        (prop::FILL_TYPE, 7),
        (prop::FILL_COLOR, 0x00CC_0000),
        (prop::FILL_BACK_COLOR, 0x0072_0000),
        (prop::FILL_FOCUS, 100),
        (prop::FILL_ANGLE, (angle << 16) as u32),
    ];
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, BASE | flips), fopt(&props), anchor(800, 800, 4000, 2400)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    let p = crate::import(&bytes).unwrap();
    let s = p.slides[0].shapes.iter().find(|s| s.fill.is_some()).expect("the rectangle imports with a fill");
    let x = s.xfrm.as_ref().unwrap();
    assert_eq!((x.flip_h, x.flip_v), (flips & FLIP_H != 0, flips & FLIP_V != 0), "the shape keeps its flips");
    let Some(Fill::Gradient(g)) = &s.fill else { panic!("not a gradient: {:?}", s.fill) };
    let GradientShape::Linear { angle: a, .. } = g.shape else { panic!("not linear: {:?}", g.shape) };
    // Gradient axis in the shape's own box (DrawingML angles turn clockwise from +x, y down), then
    // mirrored onto the slide by the shape's flips when the gradient turns with its shape.
    let (mut dx, mut dy) = (a.to_radians().cos(), a.to_radians().sin());
    if g.rotate_with_shape {
        if x.flip_h {
            dx = -dx;
        }
        if x.flip_v {
            dy = -dy;
        }
    }
    let mut stops = g.stops.clone();
    stops.sort_by(|a, b| a.pos.total_cmp(&b.pos));
    let at_end = edge.0 * dx + edge.1 * dy > 0.0;
    let stop = if at_end { stops.last() } else { stops.first() };
    format!("{:?}", stop.unwrap().color)
}

const TOP: (f64, f64) = (0.0, -1.0);
const BOTTOM: (f64, f64) = (0.0, 1.0);
const LEFT: (f64, f64) = (-1.0, 0.0);

/// The measured case: a top-to-bottom gradient on a flipV shape draws as on the unflipped shape.
#[test]
fn flip_v_keeps_a_vertical_gradient_unflipped() {
    assert_ne!(edge_colour(0, 0, TOP), edge_colour(0, 0, BOTTOM), "the test gradient has two ends");
    assert_eq!(edge_colour(0, FLIP_V, TOP), edge_colour(0, 0, TOP));
    assert_eq!(edge_colour(0, FLIP_V, BOTTOM), edge_colour(0, 0, BOTTOM));
}

/// Unverified, most likely (same rule as flipV): a left-to-right gradient on a flipH shape.
#[test]
fn flip_h_keeps_a_horizontal_gradient_unflipped() {
    assert_eq!(edge_colour(-90, FLIP_H, LEFT), edge_colour(-90, 0, LEFT));
}

#[test]
fn both_flips_keep_a_diagonal_gradient_unflipped() {
    for e in [TOP, LEFT] {
        assert_eq!(edge_colour(-45, FLIP_H | FLIP_V, e), edge_colour(-45, 0, e));
    }
}

/// Guard: a flip across the gradient's axis changes nothing (vertical gradient, flipH).
#[test]
fn guard_flip_across_the_axis_is_unchanged() {
    assert_eq!(edge_colour(0, FLIP_H, TOP), edge_colour(0, 0, TOP));
}
