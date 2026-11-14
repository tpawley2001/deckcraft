//! A line or area chart whose value axis crosses at the categories (`c:crossBetween val="midCat"`)
//! puts its first and last categories on the plot's left and right edges, and narrows the plot so
//! the end labels, centred under them, stay inside the chart (as PowerPoint draws it). Bar charts
//! and the default (`between`) keep categories at their bands' centres.
//!
//! The chart is drawn at 4 pixels per point and measured in pixels: the plot is filled green, the
//! back series blue (flat, so its fill spans the first to the last category) and the front series
//! red with a peak at the second category.
use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, Series};
use deckcraft_model::style::Fill;
use deckcraft_model::{Chart, ColorRef, Presentation, Shape, ShapeId, ShapeKind, Xfrm};

use crate::{RenderOpts, render_slide};

const SCALE: f64 = 4.0;

fn solid(r: u8, g: u8, b: u8) -> Option<Fill> {
    Some(Fill::Solid { color: ColorRef::rgb(Rgba::rgb(r, g, b)) })
}

fn chart(kind: ChartType, mid: bool, ncat: usize) -> Chart {
    let mut c = Chart::sample(kind);
    c.title = None;
    c.legend = Some("b".into());
    c.gridlines = false;
    // PowerPoint's measured labels ("5/1/2002") are about 46 pt wide; the test font draws them
    // that wide at 10.5 pt.
    c.text_size = Some(10.5);
    c.cat_cross_mid = mid;
    c.cat_ticks_mid = mid;
    c.plot_fill = solid(0, 255, 0);
    c.categories = (5..10).take(ncat).map(|m| format!("{m}/1/2002")).collect();
    let peak: Vec<Option<f64>> = (0..ncat).map(|i| Some(if i == 1 { 30.0 } else { 5.0 })).collect();
    c.series = vec![
        Series { name: "Back".into(), values: vec![Some(20.0); ncat], fill: solid(0, 0, 255), line: None, ..Default::default() },
        Series { name: "Front".into(), values: peak, fill: solid(255, 0, 0), line: None, ..Default::default() },
    ];
    c
}

/// What the chart looks like, in points: the plot's left and right edges, the back series' fill
/// extent, the x of the front series' peak, and the category labels' ink: the first label's
/// centre, its left edge and the last label's right edge.
#[derive(Debug)]
struct Probe {
    plot: (f64, f64),
    fill: (f64, f64),
    peak: f64,
    first_label: Option<f64>,
    labels: Option<(f64, f64)>,
}

fn probe(c: Chart) -> Probe {
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes = vec![Shape {
        id: ShapeId(900),
        xfrm: Some(Xfrm::new(100.0, 100.0, 432.0, 252.0)),
        kind: ShapeKind::Chart(Box::new(c)),
        ..Default::default()
    }];
    let img = render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let px = |v: f64| (v * SCALE) as u32;
    let pt = |v: u32| (f64::from(v) + 0.5) / SCALE;
    let is = |x: u32, y: u32, want: [u8; 3]| {
        let q = img.pixel(x, y);
        want.iter().zip(q.iter()).all(|(w, g)| (i32::from(*w) - i32::from(*g)).abs() < 40)
    };
    let (xs, ys) = (px(100.0)..px(532.0), px(100.0)..px(352.0));
    // The plot: its green fill (visible above the series), down to where the series end.
    let mut plot = (f64::MAX, f64::MIN);
    let mut top = u32::MAX;
    for y in ys.clone() {
        for x in xs.clone() {
            if is(x, y, [0, 255, 0]) {
                plot = (plot.0.min(pt(x)), plot.1.max(pt(x)));
                top = top.min(y);
            }
        }
    }
    let mid = px((plot.0 + plot.1) / 2.0);
    // Saturated (green, blue, red or a blend of them), unlike the white, grey and black around.
    let coloured = |x: u32, y: u32| {
        let q = img.pixel(x, y);
        let (hi, lo) = (q[..3].iter().max().copied().unwrap_or(0), q[..3].iter().min().copied().unwrap_or(0));
        hi - lo > 100
    };
    let mut bottom = top;
    while bottom < ys.end && coloured(mid, bottom + 1) {
        bottom += 1;
    }
    let (mut fill, mut peak_row, mut peak) = ((f64::MAX, f64::MIN), u32::MAX, Vec::new());
    for y in top..=bottom {
        for x in xs.clone() {
            if is(x, y, [0, 0, 255]) {
                fill = (fill.0.min(pt(x)), fill.1.max(pt(x)));
            }
            if is(x, y, [255, 0, 0]) {
                if y < peak_row {
                    peak_row = y;
                    peak.clear();
                }
                if y == peak_row {
                    peak.push(pt(x));
                }
            }
        }
    }
    // The labels' ink: dark pixels in a row band just under the plot (the legend is further down).
    // From below the value axis' "0" label, centred on the plot's bottom.
    let rows = bottom + px(4.5)..bottom + px(16.0);
    let dark = |x: u32| rows.clone().any(|y| img.pixel(x, y)[..3].iter().all(|v| *v < 160));
    let ink: Vec<u32> = xs.clone().filter(|x| dark(*x)).collect();
    // The first label ends at the first gap wider than 3 pt.
    let end = ink.windows(2).find(|w| w[1] - w[0] > px(3.0)).map_or(ink.last(), |w| w.first());
    let first = ink.first().zip(end).map(|(a, b)| (pt(*a) + pt(*b)) / 2.0);
    let peak_x = peak.iter().sum::<f64>() / peak.len().max(1) as f64;
    Probe { plot, fill, peak: peak_x, first_label: first, labels: ink.first().zip(ink.last()).map(|(a, b)| (pt(*a), pt(*b))) }
}

fn near(got: f64, want: f64, tol: f64, what: &str, p: &Probe) {
    assert!((got - want).abs() <= tol, "{what}: {got} vs {want} ({p:?})");
}

/// The first and last categories on the plot's edges, one (n - 1)th of the plot apart; the plot
/// narrowed to PowerPoint's measured edges and the first label centred on the left one.
fn assert_on_edges(kind: ChartType) {
    let p = probe(chart(kind, true, 5));
    let (x0, x1) = p.plot;
    near(p.fill.0, x0, 0.5, "first point on the left edge", &p);
    near(p.fill.1, x1, 0.5, "last point on the right edge", &p);
    near(p.peak - x0, (x1 - x0) / 4.0, 0.5, "one quarter of the plot per category", &p);
    near(x0, 134.3, 2.0, "plot left", &p);
    near(x1, 497.8, 2.0, "plot right", &p);
    near(p.first_label.unwrap_or(0.0), x0, 1.0, "first label centred on the plot's left edge", &p);
    // The end labels keep the automatic layout's right inset (10.5 pt) from both frame edges.
    let (left, right) = p.labels.unwrap_or_default();
    near(left, 110.5, 1.5, "first label's left", &p);
    near(right, 521.5, 1.5, "last label's right", &p);
}

#[test]
fn midcat_area_puts_end_categories_on_the_plot_edges() {
    assert_on_edges(ChartType::Area);
}

#[test]
fn between_area_keeps_categories_at_band_centres() {
    let p = probe(chart(ChartType::Area, false, 5));
    let (x0, x1) = p.plot;
    let w = x1 - x0;
    near(p.fill.0, x0 + w / 10.0, 0.75, "first point half a band in", &p);
    near(p.fill.1, x1 - w / 10.0, 0.75, "last point half a band in", &p);
    near(p.peak, x0 + w * 0.3, 0.75, "second point", &p);
}

#[test]
fn midcat_single_category_sits_at_the_plot_centre() {
    let mut c = chart(ChartType::Line, true, 1);
    // One point: a marker shows where it is.
    c.series.truncate(1);
    let p = probe(c);
    assert!(p.plot.0 < p.plot.1, "{p:?}");
    let first = p.first_label.unwrap_or(0.0);
    near(first, (p.plot.0 + p.plot.1) / 2.0, 1.5, "the only label at the plot centre", &p);
}

#[test]
fn midcat_reversed_axis_puts_the_first_category_on_the_right() {
    let mut c = chart(ChartType::Area, true, 5);
    c.cat_reversed = true;
    let p = probe(c);
    let (x0, x1) = p.plot;
    near(p.fill.0, x0, 0.5, "left edge", &p);
    near(p.fill.1, x1, 0.5, "right edge", &p);
    // The second category, three quarters across from the left.
    near(p.peak - x0, (x1 - x0) * 0.75, 0.5, "second category from the right", &p);
}

#[test]
fn midcat_without_category_labels_keeps_the_plot_width() {
    let mut c = chart(ChartType::Area, true, 5);
    c.x_hidden = true;
    let p = probe(c);
    let mut b = chart(ChartType::Area, false, 5);
    b.x_hidden = true;
    let between = probe(b);
    let (x0, x1) = p.plot;
    near(x0, between.plot.0, 0.5, "plot left not narrowed", &p);
    near(x1, between.plot.1, 0.5, "plot right not narrowed", &p);
    near(p.fill.0, x0, 0.5, "first point on the left edge", &p);
    near(p.fill.1, x1, 0.5, "last point on the right edge", &p);
    near(p.peak - x0, (x1 - x0) / 4.0, 0.5, "one quarter per category", &p);
}

#[test]
fn midcat_column_chart_keeps_its_bands() {
    // Bars: the back series' bars are blue; the first starts inside its band, right of the plot edge.
    let mid = probe(chart(ChartType::Column, true, 5));
    let between = probe(chart(ChartType::Column, false, 5));
    near(mid.plot.0, between.plot.0, 0.3, "plot left", &mid);
    near(mid.plot.1, between.plot.1, 0.3, "plot right", &mid);
    near(mid.fill.0, between.fill.0, 0.3, "first bar", &mid);
    near(mid.fill.1, between.fill.1, 0.3, "last bar", &mid);
}

#[test]
fn midcat_line_chart_puts_end_categories_on_the_plot_edges() {
    // Lines: the series are drawn as blue and red lines, so their extents are the end points
    // (within half a line width).
    let mut c = chart(ChartType::Line, true, 5);
    for s in &mut c.series {
        s.line = Some(deckcraft_model::style::Line::solid(
            match &s.fill {
                Some(Fill::Solid { color }) => color.clone(),
                _ => ColorRef::rgb(Rgba::rgb(0, 0, 0)),
            },
            0.5,
        ));
    }
    let p = probe(c);
    let (x0, x1) = p.plot;
    near(p.fill.0, x0, 1.0, "first point on the left edge", &p);
    near(p.fill.1, x1, 1.0, "last point on the right edge", &p);
    near(p.peak - x0, (x1 - x0) / 4.0, 1.0, "one quarter of the plot per category", &p);
    near(x0, 134.3, 2.0, "plot left", &p);
    near(x1, 497.8, 2.0, "plot right", &p);
    near(p.first_label.unwrap_or(0.0), x0, 1.0, "first label centred on the plot's left edge", &p);
    // The end labels keep the automatic layout's right inset (10.5 pt) from both frame edges.
    let (left, right) = p.labels.unwrap_or_default();
    near(left, 110.5, 1.5, "first label's left", &p);
    near(right, 521.5, 1.5, "last label's right", &p);
}
