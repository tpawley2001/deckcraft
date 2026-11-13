//! A stealth arrowhead joins its line with no gap at the notch, as PowerPoint draws it: the line's
//! shaft runs into the notch instead of stopping short of it (P02-494).
#![allow(clippy::unwrap_used)]

use super::{RenderOpts, render_slide};
use crate::raster::Image;
use deckcraft_model::style::{Line, LineEnd};
use deckcraft_model::{ColorRef, Geom, Presentation, Rgba, Shape, ShapeId, Xfrm};

const SCALE: f64 = 4.0;

fn deck_with(shapes: Vec<Shape>) -> Presentation {
    let mut p = Presentation::default();
    let s = std::sync::Arc::make_mut(&mut p.slides[0]);
    s.shapes = shapes;
    p
}

/// A red 8 pt horizontal line from (100, 100) to (300, 100) pt with a medium stealth head at the
/// end `at_tail` picks (true: the (300, 100) end), rendered at 4 px per point.
/// Head size: wl = ll = 3 x 8 = 24 pt, so the notch is 14.4 pt back from the tip.
fn arrow(at_tail: bool) -> Image {
    let end = LineEnd { kind: "stealth".into(), w: "med".into(), len: "med".into() };
    let base = Line::solid(ColorRef::rgb(Rgba::rgb(220, 0, 0)), 8.0);
    let line = if at_tail { Line { tail: Some(end), ..base } } else { Line { head: Some(end), ..base } };
    let shape =
        Shape { id: ShapeId(2), xfrm: Some(Xfrm::new(100.0, 100.0, 200.0, 0.0)), geom: Geom::preset("line"), line: Some(line), ..Default::default() };
    render_slide(&deck_with(vec![shape]), 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn is_red(img: &Image, x: f64, y: f64) -> bool {
    let p = img.straight_at((x * SCALE) as u32, (y * SCALE) as u32).unwrap();
    p[0] > 180 && p[1] < 80 && p[2] < 80 && p[3] > 200
}

/// Mirror an x position about the line's middle (x = 200) for the head end.
fn at(at_tail: bool, x: f64) -> f64 {
    if at_tail { x } else { 400.0 - x }
}

#[test]
fn stealth_line_reaches_the_notch_on_its_axis() {
    for tail in [true, false] {
        let img = arrow(tail);
        // Between the old shaft end (282.4) and the notch (285.6): PowerPoint draws the line solid.
        for x in [283.0, 284.0, 285.0] {
            assert!(is_red(&img, at(tail, x), 100.0), "tail={tail}: axis at x={x} is drawn");
        }
        assert!(is_red(&img, at(tail, 270.0), 100.0), "tail={tail}: shaft");
    }
}

#[test]
fn stealth_head_outline_is_unchanged() {
    for tail in [true, false] {
        let img = arrow(tail);
        assert!(is_red(&img, at(tail, 299.0), 100.0), "tail={tail}: just inside the tip");
        assert!(!is_red(&img, at(tail, 301.0), 100.0), "tail={tail}: past the tip");
        assert!(!is_red(&img, at(tail, 275.0), 107.0), "tail={tail}: behind the barbs, off the shaft");
        assert!(is_red(&img, at(tail, 281.6), 108.0), "tail={tail}: inside a barb");
        assert!(is_red(&img, at(tail, 281.6), 92.0), "tail={tail}: inside the other barb");
    }
}
