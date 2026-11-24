//! A bubble chart's automatic axes fit the bubbles as they are drawn: the bubbles are sized in plot
//! points (largest diameter about a quarter of the plot's shorter side at `c:bubbleScale` 100), so
//! the same data reaches further in data units on a short axis span than on a long one. Measured
//! from PowerPoint's (Microsoft 365) PDF export; the plot is the gridline box in points and the
//! axes are (min, max).

use deckcraft_model::Chart;
use deckcraft_model::chart::ChartType;
use kurbo::Rect;

use crate::chart::xy_axis_scales;

/// Single points per series: (x, y, bubble size).
fn chart(series: &[&[(f64, f64, f64)]]) -> Chart {
    let mut c = Chart::sample(ChartType::Bubble);
    let proto = c.series[0].clone();
    c.series = series
        .iter()
        .enumerate()
        .map(|(i, pts)| {
            let mut s = proto.clone();
            s.name = format!("Series {}", i + 1);
            s.x_values = pts.iter().map(|p| Some(p.0)).collect();
            s.values = pts.iter().map(|p| Some(p.1)).collect();
            s.sizes = pts.iter().map(|p| Some(p.2)).collect();
            s
        })
        .collect();
    c.categories = (0..series.iter().map(|s| s.len()).max().unwrap_or(0)).map(|i| format!("{}", i + 1)).collect();
    c.bubble_scale = None;
    c.y_min = None;
    c.y_max = None;
    c.y_major = None;
    c
}

fn limits(c: &Chart, w: f64, h: f64, label_pt: f64) -> ((f64, f64), (f64, f64)) {
    let (x, y) = xy_axis_scales(c, Rect::new(0.0, 0.0, w, h), label_pt).expect("an xy chart has two value axes");
    ((x.0, x.1), (y.0, y.1))
}

const S1: &[(f64, f64, f64)] = &[(0.7, 2.7, 10.0), (1.8, 3.2, 4.0), (2.6, 0.8, 8.0)];
const S2: &[(f64, f64, f64)] = &[(7.0, 7.2, 8.0), (8.1, 2.3, 10.0), (6.2, 8.0, 4.0)];

#[test]
fn a_big_bubble_near_zero_takes_the_value_axis_below_zero() {
    // The size-8 bubble at y 0.8 is drawn ~32 pt in radius on an 11-unit, 288 pt axis: it
    // reaches below zero, so PowerPoint's y axis runs -1..10.
    let c = chart(&[S1, S2]);
    assert_eq!(limits(&c, 352.96, 288.02, 18.0), ((-5.0, 10.0), (-1.0, 10.0)));
}

#[test]
fn the_same_bubble_on_a_short_span_stays_above_zero() {
    // Guard: one series, the same bubble is ~26 pt in radius on a 4-unit, 229 pt axis and
    // stays above zero: PowerPoint keeps 0..4 on both axes.
    let c = chart(&[S1]);
    assert_eq!(limits(&c, 317.81, 228.75, 18.0), ((0.0, 4.0), (0.0, 4.0)));
}

#[test]
fn small_bubbles_on_a_wide_axis_add_little_headroom() {
    // Eight one-point series, y max 120 given by the file, 12 pt labels: PowerPoint's x axis is
    // 0..350 (the largest bubble, size 125 at x 300, reaches ~22 pt = ~19 units).
    let pts: [(f64, f64, f64); 8] = [
        (50.0, 20.4, 60.0),
        (75.0, 70.0, 50.0),
        (225.0, 40.0, 75.0),
        (300.0, 27.4, 125.0),
        (112.0, 60.0, 70.0),
        (120.0, 30.0, 95.0),
        (70.0, 55.0, 50.0),
        (200.0, 90.0, 43.9),
    ];
    let series: Vec<&[(f64, f64, f64)]> = pts.iter().map(std::slice::from_ref).collect();
    let mut c = chart(&series);
    c.y_max = Some(120.0);
    let ((x0, x1), (y0, y1)) = limits(&c, 400.0, 174.3, 11.97);
    assert_eq!((x0, x1), (0.0, 350.0), "x axis");
    assert_eq!((y0, y1), (0.0, 120.0), "y axis (max given by the file)");
}
