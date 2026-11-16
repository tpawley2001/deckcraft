//! Automatic chart layout (`c:plotArea/c:layout` and `c:legend/c:layout` empty, ECMA-376 Part 1,
//! 21.2.2.95 / 21.2.2.93): where PowerPoint puts the legend keys of a clustered column chart with
//! the legend at the right. Expected values were measured from PowerPoint's own PDF export of a deck
//! with this frame, text size and data (points from the chart frame's top-left).

use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};
use std::sync::Arc;

const SCALE: f64 = 4.0;
const X0: f64 = 20.0;
const Y0: f64 = 20.0;
const W: f64 = 648.0;
const H: f64 = 356.4;
const TOL: f64 = 0.75;

/// PowerPoint: top of the legend key square of Series 1 and Series 2.
const KEY_TOPS: [f64; 2] = [145.68, 173.04];
/// PowerPoint: left edge of the legend key squares.
const KEY_LEFT: f64 = 566.4;

fn deck() -> Presentation {
    let mut c = Chart::sample(ChartType::Column);
    c.categories = (1..=4).map(|i| format!("Category {i}")).collect();
    c.series[0].values = [4.3, 2.5, 3.5, 4.5].into_iter().map(Some).collect();
    c.series[1].values = [2.4, 4.4, 1.8, 2.8].into_iter().map(Some).collect();
    c.series[2].values = [2.0, 2.0, 3.0, 5.0].into_iter().map(Some).collect();
    c.title = None;
    c.legend = Some("r".to_string());
    c.text_size = Some(18.0);
    c.gridlines = true;
    let mut p = Presentation::default();
    // Measured with Calibri chart text; Calibri resolves to the metric-compatible bundled Carlito.
    for m in &mut p.masters {
        Arc::make_mut(m).theme.fonts.minor.latin = "Calibri".to_string();
    }
    Arc::make_mut(&mut p.slides[0]).shapes =
        vec![Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(X0, Y0, W, H)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() }];
    p
}

/// Legend key squares right of the plot: the vertical bands of saturated (non-grey) pixels in the
/// strip where PowerPoint draws the keys, as (top, left) in points from the frame.
fn key_boxes() -> Vec<(f64, f64)> {
    let img = render_slide(&deck(), 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let px = |v: f64| (v * SCALE) as u32;
    let (x0, x1) = (px(X0 + KEY_LEFT - 12.0), px(X0 + KEY_LEFT + 22.0).min(img.width - 1));
    let (y0, y1) = (px(Y0), px(Y0 + H).min(img.height - 1));
    let coloured = |x: u32, y: u32| {
        let p = img.pixel(x, y);
        let (mx, mn) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
        mx - mn > 60
    };
    let mut boxes = vec![];
    let mut cur: Option<(u32, u32)> = None; // (top row, left column)
    for y in y0..y1 {
        let left = (x0..x1).find(|&x| coloured(x, y));
        match (left, cur) {
            (Some(l), None) => cur = Some((y, l)),
            (Some(l), Some((t, cl))) => cur = Some((t, cl.min(l))),
            (None, Some((t, l))) => {
                boxes.push((f64::from(t) / SCALE - Y0, f64::from(l) / SCALE - X0));
                cur = None;
            }
            (None, None) => {}
        }
    }
    boxes
}

#[test]
fn legend_right_keys_sit_where_powerpoint_draws_them() {
    let boxes = key_boxes();
    assert!(boxes.len() >= 2, "expected 3 legend keys, found {boxes:?}");
    for (i, want) in KEY_TOPS.iter().enumerate() {
        let (top, left) = boxes[i];
        assert!((top - want).abs() <= TOL, "Series {} key top: got {top:.2}, PowerPoint {want:.2}", i + 1);
        assert!((left - KEY_LEFT).abs() <= TOL, "Series {} key left: got {left:.2}, PowerPoint {KEY_LEFT:.2}", i + 1);
    }
}
