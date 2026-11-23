//! A horizontal bar chart with automatic layout keeps its last value-axis label (centred on the
//! plot's right edge) inside the room the plot may use: PowerPoint pulls the plot's right edge in
//! by half that label's advance width. Measured from PowerPoint's (Microsoft 365) PDF of a
//! 480 x 320 pt bar chart, chart text 18 pt Calibri, legend on the right, no title, every
//! `c:layout` empty: a 0..6 axis has its gridlines at 101.85, 193.29, 284.37 and 375.81 pt from the
//! frame's left edge; a 0..100% axis ends at 360.15 pt (step 51.66 pt).
use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use std::sync::Arc;

use crate::{RenderOpts, render_slide};

const FRAME: (f64, f64, f64, f64) = (120.0, 110.0, 480.0, 320.0);
const SCALE: f64 = 4.0;

fn chart(kind: ChartType, data: &[&[f64]]) -> Chart {
    let mut c = Chart::sample(kind);
    let ncat = data[0].len();
    let proto = c.series[0].clone();
    c.series = data
        .iter()
        .enumerate()
        .map(|(i, vals)| {
            let mut s = proto.clone();
            s.name = format!("Series {}", i + 1);
            s.values = vals.iter().map(|v| Some(*v)).collect();
            s
        })
        .collect();
    c.categories = (1..=ncat).map(|i| format!("Category {i}")).collect();
    c.vary_colors = false;
    // The files' c:gapWidth 150 and c:overlap 0 (the percent chart sets overlap 100 below).
    c.gap_width = 1.5;
    c.overlap = 0.0;
    c.title = None;
    c.legend = Some("r".to_string());
    c.text_size = Some(18.0);
    c.chart_text_size = Some(18.0);
    c.gridlines = true;
    c.y_min = None;
    c.y_max = None;
    c.y_major = None;
    c
}

fn clustered(kind: ChartType) -> Chart {
    chart(kind, &[&[4.3, 2.5, 3.5, 4.5], &[2.4, 4.4, 1.8, 2.8], &[2.0, 2.0, 3.0, 5.0]])
}

fn percent() -> Chart {
    let mut c = chart(ChartType::PercentBar, &[&[4.3, 2.5], &[2.4, 4.4]]);
    c.overlap = 1.0;
    c
}

/// Vertical gridline positions (pt from the frame's left edge): columns inside the plot band that
/// are mid-grey over most of the band's height.
fn vertical_gridlines(c: Chart) -> Vec<f64> {
    let mut p = Presentation::default();
    for m in &mut p.masters {
        let fonts = &mut Arc::make_mut(m).theme.fonts;
        fonts.minor.latin = "Calibri".into();
        fonts.major.latin = "Calibri".into();
    }
    let (x, y, w, h) = FRAME;
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(x, y, w, h)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    let img = render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    // The band between 90 and 270 pt below the frame top sits inside the plot in every case.
    let (y0, y1) = (((y + 90.0) * SCALE) as u32, ((y + 270.0) * SCALE) as u32);
    let (x0, x1) = ((x * SCALE) as u32 + 2, ((x + w) * SCALE) as u32 - 2);
    let mut cols = vec![];
    for px in x0..x1 {
        let dark = (y0..y1)
            .filter(|&py| {
                let [r, g, b, _] = img.pixel(px, py);
                r.max(g).max(b) < 235 && r.abs_diff(g) < 12 && g.abs_diff(b) < 12
            })
            .count();
        if dark * 10 >= (y1 - y0) as usize * 6 {
            cols.push(px);
        }
    }
    // Group adjacent columns into one line each, at its centre.
    let mut lines: Vec<(u32, u32)> = vec![];
    for px in cols {
        match lines.last_mut() {
            Some(l) if px <= l.1 + 2 => l.1 = px,
            _ => lines.push((px, px)),
        }
    }
    lines.iter().map(|&(a, b)| (f64::from(a + b) / 2.0 + 0.5) / SCALE - x).collect()
}

/// `intervals`: the axis' major intervals (bars may hide some gridlines, so the step is measured
/// first line to last).
fn check(lines: &[f64], right: f64, (intervals, step, tol_step): (f64, f64, f64), what: &str) {
    assert!(lines.len() >= 2, "{what}: gridlines found at {lines:?}");
    let last = *lines.last().unwrap();
    assert!((last - right).abs() <= 1.5, "{what}: plot ends {last:.2} pt from the frame's left (PowerPoint {right}); lines {lines:?}");
    let got = (last - lines[0]) / intervals;
    assert!((got - step).abs() <= tol_step, "{what}: gridline step {got:.2} pt (PowerPoint {step}); lines {lines:?}");
    assert!((lines[0] - 101.85).abs() <= 1.5, "{what}: plot starts {:.2} pt (PowerPoint 101.85); lines {lines:?}", lines[0]);
}

#[test]
fn clustered_bar_plot_leaves_room_for_the_last_value_label() {
    // "6" at 18 pt Calibri is 9.13 pt wide: the plot ends 4.56 pt short of where the label's
    // right edge may go.
    check(&vertical_gridlines(clustered(ChartType::Bar)), 375.81, (3.0, 91.32, 0.6), "clustered bar");
}

#[test]
fn percent_bar_plot_leaves_room_for_100_percent() {
    // "100%" at 18 pt Calibri is 40.25 pt wide: half of it comes off the plot.
    check(&vertical_gridlines(percent()), 360.15, (5.0, 51.66, 0.4), "percent-stacked bar");
}

#[test]
fn column_chart_plot_width_is_unchanged() {
    // Guard: under a column chart the category labels sit inside their bands; no value label is
    // centred on the plot's right edge. Its plot keeps today's right edge (same as PowerPoint's
    // within a pixel at 100 dpi in the python-pptx chart decks).
    let lines = vertical_gridlines_free_column(clustered(ChartType::Column));
    assert!((lines - 380.3).abs() <= 1.5, "column plot right edge {lines:.2} pt");
}

/// A column chart has no vertical gridlines; its plot's right edge is the rightmost dark column
/// of the horizontal gridlines' row band (the longest horizontal run).
fn vertical_gridlines_free_column(c: Chart) -> f64 {
    let mut p = Presentation::default();
    for m in &mut p.masters {
        let fonts = &mut Arc::make_mut(m).theme.fonts;
        fonts.minor.latin = "Calibri".into();
        fonts.major.latin = "Calibri".into();
    }
    let (x, y, w, h) = FRAME;
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(x, y, w, h)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    let img = render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let (x0, x1) = ((x * SCALE) as u32 + 2, ((x + w) * SCALE) as u32 - 2);
    let (mut best, mut best_end) = (0u32, 0u32);
    for py in ((y * SCALE) as u32 + 2)..(((y + h) * SCALE) as u32 - 2) {
        let mut run = 0u32;
        for px in x0..x1 {
            let [r, g, b, _] = img.pixel(px, py);
            if r.max(g).max(b) < 235 {
                run += 1;
                if run > best {
                    best = run;
                    best_end = px;
                }
            } else {
                run = 0;
            }
        }
    }
    (f64::from(best_end) + 1.0) / SCALE - x
}
