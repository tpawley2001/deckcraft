//! Direction of `.ppt` linear gradient fills ([MS-ODRAW] 2.3.7: fillType 7, fillAngle 0x018B as
//! signed 16.16 degrees). Measured from PowerPoint's PDF export of real decks: fillAngle 0 runs top to
//! bottom and -90 left to right (DrawingML 90 and 0), while the diagonals -135 and -45 run along the
//! other diagonal from `90 + fillAngle` (DrawingML 45 and 315).
#![allow(clippy::unwrap_used)]

use deckcraft_model::style::{Fill, GradientShape};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, slide_atom, streams_with_slide};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::container;

fn lin_angle(fill_angle: Option<i32>) -> f64 {
    let mut props = vec![
        (prop::FILL_BOOLS, 0x0010_0010),
        (prop::FILL_TYPE, 7),
        (prop::FILL_COLOR, 0x00CC_3333),
        (prop::FILL_BACK_COLOR, 0x00FF_00CC),
        (prop::FILL_FOCUS, 100),
    ];
    if let Some(a) = fill_angle {
        props.push((prop::FILL_ANGLE, (a << 16) as u32));
    }
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), fopt(&props), anchor(800, 800, 4000, 2400)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    let p = crate::import(&bytes).unwrap();
    let shape = p.slides[0].shapes.iter().find(|s| s.fill.is_some()).expect("the rectangle imports with a fill");
    let Some(Fill::Gradient(g)) = &shape.fill else { panic!("not a gradient: {:?}", shape.fill) };
    let GradientShape::Linear { angle, .. } = g.shape else { panic!("not linear: {:?}", g.shape) };
    angle
}

#[track_caller]
fn check(fill_angle: Option<i32>, want: f64) {
    let got = lin_angle(fill_angle);
    assert!((got - want).abs() < 1e-6, "fillAngle {fill_angle:?}: lin angle {got}, want {want}");
}

#[test]
fn no_angle_is_top_to_bottom() {
    check(None, 90.0);
    check(Some(0), 90.0);
}

/// The measured case: -90 runs left to right (fill colour at the left).
#[test]
fn minus_ninety_runs_left_to_right() {
    check(Some(-90), 0.0);
}

/// Measured from PowerPoint's PDF export: diagonal angles run along the other diagonal from
/// `90 + fillAngle` (-135 with focus 100 puts the fill colour at the top left; -45 with focus 0
/// puts it at the top right).
#[test]
fn diagonal_angles_run_along_the_other_diagonal() {
    check(Some(-135), 45.0);
    check(Some(-45), 315.0);
}

#[test]
fn ninety_runs_right_to_left() {
    check(Some(90), 180.0);
}

/// Measured from PowerPoint's PDF export of a real deck (fillAngle -210): angles below -180 run
/// from `90 + fillAngle`, not along the mirrored diagonal used for -180..0.
#[test]
fn below_minus_180_uses_ninety_plus_raw() {
    check(Some(-210), 240.0);
    check(Some(-330), 120.0);
    check(Some(-270), 180.0);
    check(Some(-180), 270.0);
}
