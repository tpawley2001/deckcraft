//! A 2-D bubble chart with automatic layout takes PowerPoint's fixed padding inside the chart frame,
//! as scatter charts do (it was inset 4% of the frame). Measured from PowerPoint's (Microsoft 365) PDF
//! of a 480 x 320 pt bubble chart, chart text 18 pt, title on, legend on the right, every `c:layout`
//! empty: the value labels start 6.5 pt inside the frame's left edge, the category label boxes end
//! 6.7 pt above its bottom, the legend text ends 10.0 pt inside its right edge and the gridlines are
//! 317.9 pt long (0 at 46.0, 4 at 363.9 pt from the frame's left).
use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use std::sync::Arc;

use crate::{RenderOpts, render_slide};

const FRAME: (f64, f64, f64, f64) = (120.0, 110.0, 480.0, 320.0);
const SCALE: f64 = 2.0;

fn chart(kind: ChartType) -> Chart {
    let pts = [(0.7, 2.7, 10.0), (1.8, 3.2, 4.0), (2.6, 0.8, 8.0)];
    let mut c = Chart::sample(kind);
    let mut s = c.series[0].clone();
    s.name = "Y-Value 1".to_string();
    s.x_values = pts.iter().map(|p| Some(p.0)).collect();
    s.values = pts.iter().map(|p| Some(p.1)).collect();
    s.sizes = if kind == ChartType::Bubble { pts.iter().map(|p| Some(p.2)).collect() } else { vec![] };
    c.series = vec![s];
    c.categories = (1..=pts.len()).map(|i| i.to_string()).collect();
    c.title = Some("Y-Value 1".to_string());
    c.legend = Some("r".to_string());
    c.text_size = Some(18.0);
    c.chart_text_size = Some(18.0);
    c.gridlines = true;
    c.y_min = None;
    c.y_max = None;
    c.y_major = None;
    c
}

/// (left, right, bottom) ink margins inside the frame and the longest dark horizontal run (a
/// gridline), all in points.
fn measure(c: Chart) -> (f64, f64, f64, f64) {
    let mut p = Presentation::default();
    // PowerPoint's reference chart is set in Calibri (the Office theme's minor font); the default
    // theme's wider face would take room from the plot on both sides.
    for m in &mut p.masters {
        let fonts = &mut Arc::make_mut(m).theme.fonts;
        fonts.minor.latin = "Calibri".into();
        fonts.major.latin = "Calibri".into();
    }
    let (x, y, w, h) = FRAME;
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(x, y, w, h)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    let img = render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let (x0, x1) = ((x * SCALE).ceil() as u32 + 2, ((x + w) * SCALE).floor() as u32 - 2);
    let (y0, y1) = ((y * SCALE).ceil() as u32 + 2, ((y + h) * SCALE).floor() as u32 - 2);
    let (mut l, mut r, mut b, mut run_max) = (u32::MAX, 0u32, 0u32, 0u32);
    for py in y0..y1 {
        let mut run = 0u32;
        for px in x0..x1 {
            let [cr, cg, cb, _] = img.pixel(px, py);
            if cr.min(cg).min(cb) < 245 {
                l = l.min(px);
                r = r.max(px);
                b = b.max(py);
                run += 1;
                run_max = run_max.max(run);
            } else {
                run = 0;
            }
        }
    }
    assert!(l < r, "no ink drawn");
    (f64::from(l) / SCALE - x, x + w - f64::from(r + 1) / SCALE, y + h - f64::from(b + 1) / SCALE, f64::from(run_max) / SCALE)
}

#[test]
fn bubble_chart_fills_its_frame() {
    let (l, r, b, grid) = measure(chart(ChartType::Bubble));
    assert!((4.0..=10.0).contains(&l), "value labels start {l} pt inside the frame (PowerPoint 6.5)");
    assert!((5.0..=13.0).contains(&b), "category labels end {b} pt above the frame bottom (PowerPoint 6.7 to the box, ~10 to the ink)");
    assert!((7.0..=15.0).contains(&r), "legend ends {r} pt inside the frame's right edge (PowerPoint 10.0)");
    // ±7.5: with Calibri text the left gutter matches PowerPoint (plot starts at 46.0 pt), but our
    // plot-to-legend gap is ~6-7 pt narrower than PowerPoint's (scatter alike; a separate fix).
    // Before automatic layout the plot was 274 pt.
    assert!((grid - 317.8).abs() <= 7.5, "gridlines are {grid} pt long (PowerPoint 317.9)");
}

#[test]
fn scatter_chart_already_fills_its_frame() {
    let (l, _, b, _) = measure(chart(ChartType::Scatter));
    assert!((4.0..=10.0).contains(&l), "scatter: value labels start {l} pt inside the frame");
    assert!((3.0..=13.0).contains(&b), "scatter: category labels end {b} pt above the frame bottom");
}
