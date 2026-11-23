//! Legend keys in a chart that mixes bar and line series. Measured on PowerPoint's PDF export: a
//! stroked line key is a ~19.25 pt stroke with round caps whatever the legend text size, and when the
//! legend holds such a line key every bar key is stretched to the same 19.25 pt width (its height
//! stays 0.5493 x the text size) and centred where the line keys are. A legend without a stroked line
//! key keeps square bar keys.

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, Series};
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

const SCALE: f64 = 4.0;
const CHART_W: f64 = 480.0;
const BLUE: Rgba = Rgba { r: 0x30, g: 0x50, b: 0xC0, a: 255 };
const RED: Rgba = Rgba { r: 0xC0, g: 0x30, b: 0x30, a: 255 };

/// A right-legend chart whose series have no values, so their colours appear only in the legend.
/// `line` is the line series' stroke: `Some(width)` for a stroked line, `None` for markers only.
fn chart(text: f64, with_line: bool, line: Option<f64>) -> Chart {
    let mut c = Chart::sample(if with_line { ChartType::Combo } else { ChartType::Column });
    c.title = None;
    c.gridlines = false;
    c.legend = Some("r".into());
    c.text_size = Some(text);
    c.categories = vec!["A".into(), "B".into()];
    c.y_min = Some(0.0);
    c.y_max = Some(1.0);
    let bar = Series {
        name: "Bars".into(),
        kind: with_line.then_some(ChartType::Column),
        values: vec![None, None],
        fill: Some(Fill::solid(ColorRef::rgb(BLUE))),
        line: Some(Line::none()),
        ..Default::default()
    };
    let mut series = vec![bar];
    if with_line {
        series.push(Series {
            name: "Line".into(),
            kind: Some(if line.is_some() { ChartType::Line } else { ChartType::LineMarkers }),
            values: vec![None, None],
            line: Some(line.map_or_else(Line::none, |w| Line::solid(ColorRef::rgb(RED), w))),
            fill: Some(Fill::solid(ColorRef::rgb(RED))),
            marker: line.is_none().then(|| "circle".to_string()),
            ..Default::default()
        });
    }
    c.series = series;
    c
}

fn render(c: Chart) -> Image {
    let sh = Shape { id: ShapeId(7), xfrm: Some(Xfrm::new(0.0, 0.0, CHART_W, 360.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn is(img: &Image, x: u32, y: u32, c: Rgba) -> bool {
    let p = img.pixel(x, y);
    p[0].abs_diff(c.r) <= 2 && p[1].abs_diff(c.g) <= 2 && p[2].abs_diff(c.b) <= 2
}

/// (width, height, centre x) in points of the pixels of colour `c` in the right-hand legend column.
fn key(img: &Image, c: Rgba) -> (f64, f64, f64) {
    let x0 = (CHART_W * 0.6 * SCALE) as u32;
    let w = ((CHART_W * SCALE) as u32).min(img.width);
    let pts: Vec<(u32, u32)> = (0..img.height).flat_map(|y| (x0..w).map(move |x| (x, y))).filter(|(x, y)| is(img, *x, *y, c)).collect();
    assert!(!pts.is_empty(), "no legend key drawn");
    let xs: Vec<u32> = pts.iter().map(|p| p.0).collect();
    let ys: Vec<u32> = pts.iter().map(|p| p.1).collect();
    let (xmin, xmax) = (*xs.iter().min().expect("min"), *xs.iter().max().expect("max"));
    let (ymin, ymax) = (*ys.iter().min().expect("min"), *ys.iter().max().expect("max"));
    (f64::from(xmax - xmin + 1) / SCALE, f64::from(ymax - ymin + 1) / SCALE, f64::from(xmin + xmax + 1) / 2.0 / SCALE)
}

#[test]
fn bar_key_stretches_to_the_line_key_at_18pt() {
    let img = render(chart(18.0, true, Some(3.5)));
    let (w, h, _) = key(&img, BLUE);
    assert!((18.5..=20.0).contains(&w), "bar key {w} pt wide, PowerPoint 19.0 pt beside a line key");
    assert!((9.0..=10.75).contains(&h), "bar key {h} pt tall, PowerPoint 9.75 pt (0.5493 em)");
}

#[test]
fn bar_key_stretches_to_the_line_key_at_12pt() {
    let img = render(chart(12.0, true, Some(2.25)));
    let (w, h, _) = key(&img, BLUE);
    assert!((18.5..=20.0).contains(&w), "bar key {w} pt wide, PowerPoint 19.25 pt beside a line key");
    assert!((6.0..=7.25).contains(&h), "bar key {h} pt tall, PowerPoint ~6.5 pt (0.5493 em)");
}

#[test]
fn line_key_length_does_not_shrink_with_the_text() {
    let img = render(chart(12.0, true, Some(2.25)));
    let (w, h, _) = key(&img, RED);
    assert!((20.5..=22.5).contains(&w), "line key ink {w} pt wide, PowerPoint 21.5 pt (19.25 pt stroke + round caps)");
    assert!((1.75..=3.25).contains(&h), "line key {h} pt tall, the 2.25 pt stroke");
}

#[test]
fn bar_and_line_keys_share_a_centre() {
    for (text, lw) in [(18.0, 3.5), (12.0, 2.25)] {
        let img = render(chart(text, true, Some(lw)));
        let (_, _, bx) = key(&img, BLUE);
        let (_, _, lx) = key(&img, RED);
        assert!((bx - lx).abs() <= 0.75, "at {text} pt the bar key is centred at {bx}, the line key at {lx}");
    }
}

#[test]
fn bar_only_legend_keeps_the_square_key() {
    let (w, h, _) = key(&render(chart(18.0, false, None)), BLUE);
    assert!((9.0..=10.75).contains(&w) && (9.0..=10.75).contains(&h), "bar-only key {w} x {h} pt, PowerPoint 9.89 pt square");
}

#[test]
fn bar_with_marker_only_series_keeps_the_square_key() {
    let (w, h, _) = key(&render(chart(12.0, true, None)), BLUE);
    assert!((6.0..=7.25).contains(&w) && (6.0..=7.25).contains(&h), "key {w} x {h} pt: PowerPoint keeps it square without a stroked line key");
}
