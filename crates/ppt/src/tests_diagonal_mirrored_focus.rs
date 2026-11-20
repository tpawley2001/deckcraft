//! `.ppt` shaded fills ([MS-ODRAW] 2.3.7: fillType 7) at a diagonal fillAngle with a mirrored
//! fillFocus (0 < |focus| < 100). Measured from PowerPoint's PDF export of real decks: on the
//! diagonals (-135, -45) PowerPoint keeps the mirrored axis but swaps the colour roles that the same
//! focus has at fillAngle 0, so -135 / +50 draws like 0 / -50 and -45 / -50 like 0 / +50. Focus 0
//! and 100, axis angles and angles below -180 keep their measured behaviour.
#![allow(clippy::unwrap_used)]

use deckcraft_model::style::{Fill, GradientShape};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, slide_atom, streams_with_slide};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::container;

const FILL: u32 = u32::from_le_bytes([0xFF, 0xFF, 0xCC, 0]);
const BACK: u32 = u32::from_le_bytes([0x76, 0x76, 0x76, 0]);

/// (position, colour) of the only shape's gradient stops, plus its linear angle.
fn gradient(fill_angle: Option<i32>, focus: i32) -> (Vec<(f64, String)>, f64) {
    let mut props = vec![
        (prop::FILL_BOOLS, 0x0010_0010),
        (prop::FILL_TYPE, 7),
        (prop::FILL_COLOR, FILL),
        (prop::FILL_BACK_COLOR, BACK),
        (prop::FILL_FOCUS, focus as u32),
    ];
    if let Some(a) = fill_angle {
        props.push((prop::FILL_ANGLE, (a << 16) as u32));
    }
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), fopt(&props), anchor(800, 800, 4000, 2400)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    let p = crate::import(&bytes).unwrap();
    let scheme = p.masters[0].scheme();
    let shape = p.slides[0].shapes.iter().find(|s| s.fill.is_some()).expect("the rectangle imports with a fill");
    let Some(Fill::Gradient(g)) = &shape.fill else { panic!("not a gradient: {:?}", shape.fill) };
    let GradientShape::Linear { angle, .. } = g.shape else { panic!("not linear: {:?}", g.shape) };
    let stops = g
        .stops
        .iter()
        .map(|s| {
            let c = s.color.resolve(&scheme, None);
            ((s.pos * 1000.0).round() / 1000.0, format!("{:02x}{:02x}{:02x}", c.r, c.g, c.b))
        })
        .collect();
    (stops, angle)
}

#[track_caller]
fn same_stops_as(fill_angle: i32, focus: i32, like_focus_at_zero: i32, want_angle: f64) {
    let (got, angle) = gradient(Some(fill_angle), focus);
    let (want, _) = gradient(None, like_focus_at_zero);
    assert_eq!(got, want, "fillAngle {fill_angle} focus {focus} should draw like fillAngle 0 focus {like_focus_at_zero}");
    assert!((angle - want_angle).abs() < 1e-6, "fillAngle {fill_angle}: lin angle {angle}, want {want_angle}");
}

#[test]
fn minus_135_with_focus_50_puts_the_fill_colour_in_the_middle() {
    same_stops_as(-135, 50, -50, 45.0);
}

#[test]
fn minus_135_with_focus_minus_50_puts_the_back_colour_in_the_middle() {
    same_stops_as(-135, -50, 50, 45.0);
}

#[test]
fn minus_45_with_focus_minus_50_puts_the_back_colour_in_the_middle() {
    same_stops_as(-45, -50, 50, 315.0);
}

#[test]
fn diagonal_focus_0_and_100_keep_their_colour_order() {
    same_stops_as(-135, 100, 100, 45.0);
    same_stops_as(-135, 0, 0, 45.0);
    same_stops_as(-45, 0, 0, 315.0);
}

#[test]
fn axis_angles_keep_the_angle_zero_colour_roles() {
    same_stops_as(-90, 50, 50, 0.0);
    same_stops_as(-90, -50, -50, 0.0);
}

#[test]
fn angles_below_minus_180_keep_the_angle_zero_colour_roles() {
    same_stops_as(-210, 50, 50, 240.0);
}
