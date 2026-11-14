//! A 2-D radar chart with automatic layout takes PowerPoint's fixed padding inside the chart frame,
//! as column, line and scatter charts do (it was inset 4% of the frame with a smaller web). Measured
//! from PowerPoint's (Microsoft 365) PDF of a 480 x 320 pt radar chart, chart text 18 pt, title on,
//! legend on the right, every `c:layout` empty, value axis 0..10 by 2: the web's centre is 203.5 pt
//! from the frame's left, its radius (centre to the 10 ring) is 108.9 pt, and the legend text ends
//! 10.0 pt inside the frame's right edge.
use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use std::sync::Arc;

use crate::{RenderOpts, render_slide};

const FRAME: (f64, f64, f64, f64) = (120.0, 110.0, 480.0, 320.0);
const SCALE: f64 = 2.0;

fn chart() -> Chart {
    let mut c = Chart::sample(ChartType::Radar);
    let mut s = c.series[0].clone();
    s.name = "Sales".to_string();
    s.values = [8.2, 3.2, 1.4, 1.2].iter().map(|v| Some(*v)).collect();
    s.x_values = vec![];
    s.sizes = vec![];
    c.series = vec![s];
    c.categories = ["1st Qtr", "2nd Qtr", "3rd Qtr", "4th Qtr"].iter().map(|t| (*t).to_string()).collect();
    c.title = Some("Sales".to_string());
    c.legend = Some("r".to_string());
    c.text_size = Some(18.0);
    c.chart_text_size = Some(18.0);
    c.gridlines = true;
    c.y_min = Some(0.0);
    c.y_max = Some(10.0);
    c.y_major = Some(2.0);
    c
}

/// (right ink margin inside the frame, longest dark vertical run = the vertical spoke, its x from
/// the frame's left), all in points.
fn measure(c: Chart) -> (f64, f64, f64) {
    let mut p = Presentation::default();
    // PowerPoint's reference chart is set in Calibri (the Office theme's minor font).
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
    let dark = |px: u32, py: u32| {
        let [cr, cg, cb, _] = img.pixel(px, py);
        cr.min(cg).min(cb) < 245
    };
    let mut r = 0u32;
    let (mut best, mut best_x) = (0u32, 0u32);
    for px in x0..x1 {
        let mut run = 0u32;
        for py in y0..y1 {
            if dark(px, py) {
                r = r.max(px);
                run += 1;
                if run > best {
                    best = run;
                    best_x = px;
                }
            } else {
                run = 0;
            }
        }
    }
    assert!(best > 0, "no ink drawn");
    (x + w - f64::from(r + 1) / SCALE, f64::from(best) / SCALE, (f64::from(best_x) + 0.5) / SCALE - x)
}

#[test]
fn radar_chart_fills_its_frame() {
    let (right, spoke, spoke_x) = measure(chart());
    assert!((spoke - 217.8).abs() <= 4.0, "vertical spoke is {spoke} pt long (PowerPoint 2 x 108.9; was ~205.6)");
    assert!((spoke_x - 203.5).abs() <= 4.0, "web centre is {spoke_x} pt from the frame's left (PowerPoint 203.5; was ~191.2)");
    assert!((7.0..=14.0).contains(&right), "legend ends {right} pt inside the frame's right edge (PowerPoint 10.0)");
}
