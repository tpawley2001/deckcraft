//! A `.ppt` shape that is both flipped (fFlipH / fFlipV, [MS-ODRAW] 2.2.40 OfficeArtFSP) and turned
//! (rotation 0x0004) draws its linear gradient fill ([MS-ODRAW] 2.3.7: fillType 7, fillAngle 0x018B) at
//! the angle the same shape has with no flip and no rotation: PowerPoint ignores the rotation as well
//! as the flips. Without a flip the gradient turns with the shape. Measured from PowerPoint's PDF
//! export of real decks: rot 90 + flipH and rot 90 + flipV strips run left to right on the page, rot 180
//! + flipV runs top to bottom, and unflipped arrows at 90/180/270 turn with the shape. These tests
//! follow the gradient axis onto the slide the way DrawingML draws it (flip in the shape's box, then
//! turn by `rot`, when the gradient turns with its shape) and compare the colour at a page edge. (P02-1297)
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

/// The colour (as debug text) a rectangle with a linear gradient (fillAngle `angle` degrees), the
/// flip bits `flips` and the rotation `rot` (whole degrees) draws at the page edge in direction
/// `edge` (unit vector, y down).
fn edge_colour(angle: i32, flips: u32, rot: i32, edge: (f64, f64)) -> String {
    let mut props = vec![
        (prop::FILL_BOOLS, 0x0010_0010),
        (prop::FILL_TYPE, 7),
        (prop::FILL_COLOR, 0x00CC_0000),
        (prop::FILL_BACK_COLOR, 0x0072_0000),
        (prop::FILL_FOCUS, 100),
        (prop::FILL_ANGLE, (angle << 16) as u32),
    ];
    if rot != 0 {
        props.insert(0, (prop::ROTATION, (rot << 16) as u32));
    }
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
    // mirrored by the flips and turned by the rotation onto the slide when it turns with its shape.
    let (mut dx, mut dy) = (a.to_radians().cos(), a.to_radians().sin());
    if g.rotate_with_shape {
        if x.flip_h {
            dx = -dx;
        }
        if x.flip_v {
            dy = -dy;
        }
        let (sn, cs) = x.rot.to_radians().sin_cos();
        (dx, dy) = (dx * cs - dy * sn, dx * sn + dy * cs);
    }
    let along = edge.0 * dx + edge.1 * dy;
    if along.abs() < 0.5 {
        // The gradient runs across this edge's direction: the edge has no single end colour.
        return format!("across ({dx:.3}, {dy:.3})");
    }
    let mut stops = g.stops.clone();
    stops.sort_by(|a, b| a.pos.total_cmp(&b.pos));
    let stop = if along > 0.0 { stops.last() } else { stops.first() };
    format!("{:?}", stop.unwrap().color)
}

const TOP: (f64, f64) = (0.0, -1.0);
const BOTTOM: (f64, f64) = (0.0, 1.0);
const LEFT: (f64, f64) = (-1.0, 0.0);
const RIGHT: (f64, f64) = (1.0, 0.0);

/// Measured: a left-to-right gradient (fillAngle -90) on a flipH shape turned 90 degrees still runs
/// left to right on the page.
#[test]
fn flip_h_rot_90_keeps_a_horizontal_gradient() {
    assert_ne!(edge_colour(-90, 0, 0, LEFT), edge_colour(-90, 0, 0, RIGHT), "the test gradient has two ends");
    assert_eq!(edge_colour(-90, FLIP_H, 90, LEFT), edge_colour(-90, 0, 0, LEFT));
    assert_eq!(edge_colour(-90, FLIP_H, 90, RIGHT), edge_colour(-90, 0, 0, RIGHT));
}

/// Measured: the same on a flipV shape turned 90 degrees.
#[test]
fn flip_v_rot_90_keeps_a_horizontal_gradient() {
    assert_eq!(edge_colour(-90, FLIP_V, 90, LEFT), edge_colour(-90, 0, 0, LEFT));
    assert_eq!(edge_colour(-90, FLIP_V, 90, RIGHT), edge_colour(-90, 0, 0, RIGHT));
}

/// Measured: a top-to-bottom gradient (fillAngle 0) on a flipV shape turned 180 degrees still runs
/// top to bottom.
#[test]
fn flip_v_rot_180_keeps_a_vertical_gradient() {
    assert_ne!(edge_colour(0, 0, 0, TOP), edge_colour(0, 0, 0, BOTTOM), "the test gradient has two ends");
    assert_eq!(edge_colour(0, FLIP_V, 180, TOP), edge_colour(0, 0, 0, TOP));
    assert_eq!(edge_colour(0, FLIP_V, 180, BOTTOM), edge_colour(0, 0, 0, BOTTOM));
}

/// Same rule, the other turn and a flipH: a vertical gradient on a flipH shape turned 270 degrees.
#[test]
fn flip_h_rot_270_keeps_a_vertical_gradient() {
    assert_eq!(edge_colour(0, FLIP_H, 270, TOP), edge_colour(0, 0, 0, TOP));
}

/// Measured: both flips and 180 degrees, a top-to-bottom gradient still starts at the top.
#[test]
fn both_flips_rot_180_keeps_a_vertical_gradient() {
    assert_eq!(edge_colour(0, FLIP_H | FLIP_V, 180, TOP), edge_colour(0, 0, 0, TOP));
}

/// Guard (measured on unflipped arrows at 90/180/270): with no flip the gradient turns with the
/// shape: a left-to-right gradient turned 90 degrees clockwise starts at the top, turned 180 at the
/// right; a top-to-bottom one turned 270 starts at the left.
#[test]
fn guard_no_flip_turns_with_the_shape() {
    assert_eq!(edge_colour(-90, 0, 90, TOP), edge_colour(-90, 0, 0, LEFT));
    assert_eq!(edge_colour(-90, 0, 180, RIGHT), edge_colour(-90, 0, 0, LEFT));
    assert_eq!(edge_colour(0, 0, 270, LEFT), edge_colour(0, 0, 0, TOP));
}
