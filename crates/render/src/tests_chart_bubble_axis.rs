//! A bubble chart's automatic axes leave room for the bubbles, as PowerPoint scales them. Measured
//! from PowerPoint's rendering (Microsoft 365) of bubble charts with axis labels at 18 pt: the plot
//! is the gridline box in points, the axes are (min, max, major unit). The bubbles' extent widens
//! both axes, by less at a smaller `c:bubbleScale`; a scatter chart's axes are unchanged.

use deckcraft_model::Chart;
use deckcraft_model::chart::ChartType;
use kurbo::Rect;

use crate::chart::xy_axis_scales;

const LABEL_PT: f64 = 18.0;

type Scale = (f64, f64, f64);

/// One series of (x, y, bubble size) points.
type Points<'a> = &'a [(f64, f64, f64)];

const PY_PPTX: Points = &[(0.7, 2.7, 10.0), (1.8, 3.2, 4.0), (2.6, 0.8, 8.0)];

fn chart(kind: ChartType, series: &[Points], bubble_scale: Option<f64>) -> Chart {
    let mut c = Chart::sample(kind);
    let proto = c.series[0].clone();
    c.series = series
        .iter()
        .enumerate()
        .map(|(i, pts)| {
            let mut s = proto.clone();
            s.name = format!("Series {}", i + 1);
            s.x_values = pts.iter().map(|p| Some(p.0)).collect();
            s.values = pts.iter().map(|p| Some(p.1)).collect();
            s.sizes = if kind == ChartType::Bubble { pts.iter().map(|p| Some(p.2)).collect() } else { vec![] };
            s
        })
        .collect();
    c.categories = (0..series.iter().map(|s| s.len()).max().unwrap_or(0)).map(|i| format!("{}", i + 1)).collect();
    c.bubble_scale = bubble_scale;
    c.y_min = None;
    c.y_max = None;
    c.y_major = None;
    c
}

fn scales(c: &Chart, w: f64, h: f64) -> (Scale, Scale) {
    xy_axis_scales(c, Rect::new(0.0, 0.0, w, h), LABEL_PT).expect("an xy chart has two value axes")
}

#[test]
fn bubbles_widen_both_axes_to_4() {
    let c = chart(ChartType::Bubble, &[PY_PPTX], None);
    assert_eq!(scales(&c, 317.81, 228.75), ((0.0, 4.0, 1.0), (0.0, 4.0, 0.5)));
}

#[test]
fn a_smaller_bubble_scale_widens_the_x_axis_less() {
    let c = chart(ChartType::Bubble, &[PY_PPTX], Some(70.0));
    assert_eq!(scales(&c, 317.81, 228.75), ((0.0, 3.0, 1.0), (0.0, 4.0, 0.5)));
}

#[test]
fn a_bubble_near_zero_takes_the_x_axis_below_zero() {
    let s2: Points = &[(7.0, 7.2, 8.0), (8.1, 2.3, 10.0), (6.2, 8.0, 4.0)];
    let c = chart(ChartType::Bubble, &[PY_PPTX, s2], None);
    // PowerPoint draws the size-8 bubble at y 0.8 reaching below zero and extends y to -1 (12
    // gridlines in the 288 pt box; re-measured 11-24 from the same PDF page).
    assert_eq!(scales(&c, 352.96, 288.02), ((-5.0, 10.0, 5.0), (-1.0, 10.0, 1.0)));
}

#[test]
fn a_negative_y_value_gets_room_below_it_too() {
    let pts: Points = &[(0.7, 2.7, 10.0), (1.8, 3.2, 4.0), (2.6, -3.8, 8.0)];
    let c = chart(ChartType::Bubble, &[pts], None);
    assert_eq!(scales(&c, 426.60, 235.58), ((0.0, 4.0, 1.0), (-5.0, 5.0, 1.0)));
}

#[test]
fn a_short_plot_labels_every_whole_unit() {
    let c = chart(ChartType::Bubble, &[PY_PPTX], None);
    assert_eq!(scales(&c, 269.63, 170.91), ((0.0, 4.0, 1.0), (0.0, 4.0, 1.0)));
    assert_eq!(scales(&c, 256.34, 162.05), ((0.0, 4.0, 1.0), (0.0, 4.0, 1.0)));
}

/// Guard: a scatter chart (no bubbles) is not widened for bubbles: its x axis is an ordinary
/// horizontal value axis ([`value_axis_max_intervals`], PowerPoint draws this one 0..3 by 1).
///
/// [`value_axis_max_intervals`]: deckcraft_model::chart::value_axis_max_intervals
#[test]
fn scatter_axes_are_unchanged() {
    let c = chart(ChartType::Scatter, &[PY_PPTX], None);
    let w = 317.81;
    let h = 228.75;
    let x = crate::chart::xy_axis_scales(&c, Rect::new(0.0, 0.0, w, h), LABEL_PT).unwrap().0;
    let x_intervals = deckcraft_model::chart::value_axis_max_intervals(w, LABEL_PT, true);
    let today = deckcraft_model::chart::axis_scale(0.0, 2.6, None, None, None, x_intervals, false);
    assert_eq!(x, (0.0, 3.0, 1.0));
    assert_eq!(x, today);
    let y = c.axis_scale(false, deckcraft_model::chart::value_axis_max_intervals(h, LABEL_PT, false)).unwrap();
    assert_eq!(scales(&c, w, h).1, y);
}

/// Guard: bounds the file gives are kept.
#[test]
fn a_file_given_y_axis_is_kept() {
    let mut c = chart(ChartType::Bubble, &[PY_PPTX], None);
    c.y_min = Some(0.0);
    c.y_max = Some(3.5);
    c.y_major = Some(0.5);
    assert_eq!(scales(&c, 317.81, 228.75).1, (0.0, 3.5, 0.5));
}
