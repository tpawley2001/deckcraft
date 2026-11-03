//! Office 2016 waterfall charts drawn as PowerPoint draws them: `gapWidth` is the gap as a
//! fraction of one bar (0.5: bars two thirds of their slot), connector lines only when the chart
//! asks for them, and a decrease's outside-end label under the bar's lower end.
//!
//! The charts are the model the chartEx reader makes of a part with eight points (100, 20, 50,
//! -40, 130 total, -60, 70, 140 total) and no category data.

use std::sync::Arc;

use deckcraft_model::chart::{ChartType, Series};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

const X0: u32 = 60;
const X1: u32 = 900;
const Y0: u32 = 60;
const Y1: u32 = 500;

fn waterfall(connectors: bool, labels: bool) -> Chart {
    let values = [100.0, 20.0, 50.0, -40.0, 130.0, -60.0, 70.0, 140.0];
    Chart {
        kind: ChartType::Waterfall,
        series: vec![Series {
            name: "Amount".into(),
            values: values.iter().map(|v| Some(*v)).collect(),
            data_labels: Some(labels),
            ..Default::default()
        }],
        subtotals: vec![0, 4, 7],
        gap_width: 0.5,
        waterfall_connectors: connectors,
        index_categories: true,
        data_labels: labels,
        vary_colors: true,
        title: None,
        legend: None,
        gridlines: false,
        ..Default::default()
    }
}

fn render(c: Chart) -> Image {
    let mut p = Presentation::default();
    let sh = Shape {
        id: ShapeId(700),
        xfrm: Some(Xfrm::new(f64::from(X0), f64::from(Y0), f64::from(X1 - X0), f64::from(Y1 - Y0))),
        kind: ShapeKind::Chart(Box::new(c)),
        ..Default::default()
    };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() })
}

fn inked(img: &Image, x: u32, y: u32) -> bool {
    let p = img.pixel(x, y);
    p[..3].iter().any(|c| *c < 235)
}

/// Runs of ink at least 12 px long along row `y`, as (start, end) columns.
fn runs(img: &Image, y: u32) -> Vec<(u32, u32)> {
    let mut out = vec![];
    let mut start = None;
    for x in X0..=X1 {
        match (inked(img, x, y) && x < X1, start) {
            (true, None) => start = Some(x),
            (false, Some(s)) => {
                if x - s >= 12 {
                    out.push((s, x));
                }
                start = None;
            }
            _ => {}
        }
    }
    out
}

/// The lowest row (above the axis line) crossing exactly `n` bars, and those bars.
fn bars_row(img: &Image, n: usize) -> (u32, Vec<(u32, u32)>) {
    let lowest = (Y0..Y1).rev().find(|y| runs(img, *y).len() == n).expect("a row through the bars");
    // A few rows above the lowest, clear of the axis line's anti-aliasing.
    let y = lowest - 4;
    (y, runs(img, y))
}

/// Mean bar width over slot pitch, for bars in slots `slots` (ascending).
fn width_over_pitch(bars: &[(u32, u32)], slots: &[usize]) -> f64 {
    let centre = |r: &(u32, u32)| f64::from(r.0 + r.1) / 2.0;
    let pitch = (centre(&bars[bars.len() - 1]) - centre(&bars[0])) / (slots[slots.len() - 1] - slots[0]) as f64;
    let width = bars.iter().map(|r| f64::from(r.1 - r.0)).sum::<f64>() / bars.len() as f64;
    width / pitch
}

#[test]
fn gap_width_half_a_bar_makes_bars_two_thirds_of_their_slot() {
    let img = render(waterfall(false, false));
    // Near the axis only the three totals (slots 0, 4 and 7) stand.
    let (_, bars) = bars_row(&img, 3);
    let ratio = width_over_pitch(&bars, &[0, 4, 7]);
    assert!((ratio - 0.667).abs() <= 0.03, "bar / slot {ratio:.3}");
}

/// The column halfway between slots 1 and 2, above the bars' row: where the connector from bar
/// 1's end (120) to bar 2's start would cross.
fn gap_ink(img: &Image) -> usize {
    let (y, bars) = bars_row(img, 3);
    let centre = |r: &(u32, u32)| f64::from(r.0 + r.1) / 2.0;
    let pitch = (centre(&bars[2]) - centre(&bars[0])) / 7.0;
    let x = (centre(&bars[0]) + pitch * 1.5).round() as u32;
    (Y0..y).filter(|yy| inked(img, x, *yy)).count()
}

#[test]
fn connector_lines_only_when_the_chart_asks() {
    assert_eq!(gap_ink(&render(waterfall(false, false))), 0, "no connector without connectorLines");
    assert!(gap_ink(&render(waterfall(true, false))) > 0, "connectorLines draws a connector");
}

#[test]
fn a_decrease_label_sits_under_the_bar() {
    let img = render(waterfall(false, true));
    let (_, bars) = bars_row(&img, 3);
    let centre = |r: &(u32, u32)| f64::from(r.0 + r.1) / 2.0;
    let pitch = (centre(&bars[2]) - centre(&bars[0])) / 7.0;
    let half = f64::from(bars[0].1 - bars[0].0) / 2.0 - 3.0;
    // Bar 3 (170 down to 130): its column's longest run of ink is the bar.
    let cx = centre(&bars[0]) + pitch * 3.0;
    let x = cx.round() as u32;
    let mut best = (0, 0);
    let mut start = None;
    for y in Y0..=Y1 {
        match (inked(&img, x, y) && y < Y1, start) {
            (true, None) => start = Some(y),
            (false, Some(s)) => {
                if y - s > best.1 - best.0 {
                    best = (s, y);
                }
                start = None;
            }
            _ => {}
        }
    }
    let (top, bottom) = best;
    assert!(bottom - top > 20, "bar 3 found: {top}..{bottom}");
    let ink_in = |y0: u32, y1: u32| {
        (y0..y1).flat_map(|y| (((cx - half) as u32)..((cx + half) as u32)).map(move |x| (x, y))).filter(|(x, y)| inked(&img, *x, *y)).count()
    };
    assert!(ink_in(bottom + 1, bottom + 24) > 0, "the label is under the bar");
    assert_eq!(ink_in(top.saturating_sub(24), top - 1), 0, "nothing above the decrease");
}

#[test]
fn classic_bar_gap_width_150_still_gives_bars_two_fifths_of_their_slot() {
    let mut c = Chart::sample(ChartType::Column);
    c.title = None;
    c.legend = None;
    c.gridlines = false;
    c.data_labels = false;
    c.series.truncate(1);
    c.series[0].data_labels = None;
    c.categories = ["A", "B", "C", "D"].iter().map(ToString::to_string).collect();
    c.series[0].values = vec![Some(5.0); 4];
    (c.gap_width, c.overlap) = (1.5, 0.0);
    let img = render(c);
    let (_, bars) = bars_row(&img, 4);
    let ratio = width_over_pitch(&bars, &[0, 1, 2, 3]);
    assert!((ratio - 0.4).abs() <= 0.03, "bar / slot {ratio:.3}");
}
