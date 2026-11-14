//! Waterfall and box & whisker charts (`cx:chartSpace`) with automatic layout take PowerPoint's
//! fixed padding inside the chart frame, as the measured column and bar charts do. PowerPoint's
//! PDF of a 640 x 426.67 pt waterfall: the value labels start 5.4 pt inside the frame's left edge,
//! the category labels end 5.6 pt above its bottom and the plot ends ~6.5 pt inside its right edge
//! (the older rule inset everything 4% of the frame: 25.6 pt).
use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use std::sync::Arc;

use crate::{RenderOpts, render_slide};

const FRAME: (f64, f64, f64, f64) = (160.0, 56.67, 640.0, 426.67);

/// The ink inside the frame: (leftmost, rightmost, lowest) in points from the frame's left, right
/// and bottom edges.
fn ink_margins(c: Chart) -> (f64, f64, f64) {
    let mut p = Presentation::default();
    let (x, y, w, h) = FRAME;
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(x, y, w, h)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    let img = render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    let (mut l, mut r, mut b) = (u32::MAX, 0u32, 0u32);
    for py in (y.ceil() as u32 + 1)..((y + h).floor() as u32 - 1) {
        for px in (x.ceil() as u32 + 1)..((x + w).floor() as u32 - 1) {
            let [cr, cg, cb, _] = img.pixel(px, py);
            if cr.min(cg).min(cb) < 245 {
                l = l.min(px);
                r = r.max(px);
                b = b.max(py);
            }
        }
    }
    assert!(l < r, "no ink drawn");
    (f64::from(l) - x, x + w - f64::from(r + 1), y + h - f64::from(b + 1))
}

fn bare(kind: ChartType) -> Chart {
    let mut c = Chart::sample(kind);
    c.title = None;
    c.legend = None;
    c
}

fn assert_padded(kind: ChartType) {
    let (l, r, b) = ink_margins(bare(kind));
    assert!((4.0..=9.0).contains(&l), "{kind:?}: value labels start {l} pt inside the frame (PowerPoint 5.4)");
    assert!((3.0..=9.0).contains(&b), "{kind:?}: category labels end {b} pt above the frame bottom (PowerPoint 5.6)");
    assert!((3.0..=12.0).contains(&r), "{kind:?}: plot ends {r} pt inside the frame's right edge (PowerPoint ~6.5)");
}

#[test]
fn waterfall_fills_its_frame() {
    assert_padded(ChartType::Waterfall);
}

#[test]
fn box_whisker_fills_its_frame() {
    assert_padded(ChartType::BoxWhisker);
}

#[test]
fn funnel_keeps_its_inset() {
    let (l, _, _) = ink_margins(bare(ChartType::Funnel));
    assert!(l >= 0.04 * FRAME.2 - 1.0, "funnel: ink starts {l} pt inside the frame");
}
