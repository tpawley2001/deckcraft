//! A line series drawn with markers shows its marker on the legend key line, as PowerPoint does. The
//! legend marker is capped at the default size: on PowerPoint's PDF, size-7, size-24 and size-36 markers
//! all measure 10-11 pt in the legend while the plot draws them at full size. Series without markers keep
//! the plain line key (3.75 pt tall stroke for a 3.5 pt line).

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, Series};
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

const SCALE: f64 = 4.0;
const CHART_W: f64 = 480.0;
const BLUE: Rgba = Rgba { r: 0x30, g: 0x50, b: 0xC0, a: 255 };

/// A chart whose only series has no values, so `BLUE` appears only in its legend key.
fn chart(kind: ChartType, marker: Option<&str>, size: Option<f64>) -> Chart {
    let mut c = Chart::sample(kind);
    c.title = None;
    c.gridlines = false;
    c.legend = Some("r".into());
    c.text_size = Some(18.0);
    c.categories = vec!["A".into(), "B".into()];
    c.y_min = Some(0.0);
    c.y_max = Some(1.0);
    c.series = vec![Series {
        name: "Series 1".into(),
        values: vec![None, None],
        line: Some(Line::solid(ColorRef::rgb(BLUE), 3.5)),
        fill: Some(Fill::solid(ColorRef::rgb(BLUE))),
        marker: marker.map(str::to_string),
        marker_size: size,
        ..Default::default()
    }];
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

/// The (width, height) in points of the pixels of colour `c` in the right-hand legend column.
fn key_size(img: &Image, c: Rgba) -> (f64, f64) {
    let x0 = (CHART_W * 0.7 * SCALE) as u32;
    let w = ((CHART_W * SCALE) as u32).min(img.width);
    let pts: Vec<(u32, u32)> = (0..img.height).flat_map(|y| (x0..w).map(move |x| (x, y))).filter(|(x, y)| is(img, *x, *y, c)).collect();
    assert!(!pts.is_empty(), "no legend key drawn");
    let span = |v: Vec<u32>| f64::from(v.iter().max().expect("max") - v.iter().min().expect("min") + 1) / SCALE;
    (span(pts.iter().map(|p| p.0).collect()), span(pts.iter().map(|p| p.1).collect()))
}

#[test]
fn automatic_marker_sits_on_the_key_line() {
    let (w, h) = key_size(&render(chart(ChartType::LineMarkers, None, None)), BLUE);
    assert!((21.5..=24.5).contains(&w), "key {w} pt long, PowerPoint 23 pt at 18 pt text");
    assert!((7.0..=12.0).contains(&h), "key {h} pt tall: PowerPoint draws the size-7 diamond (~10.5 pt) on the line");
}

#[test]
fn big_markers_are_capped_in_the_legend() {
    for (symbol, size) in [("circle", 24.0), ("triangle", 36.0)] {
        let (_, h) = key_size(&render(chart(ChartType::LineMarkers, Some(symbol), Some(size))), BLUE);
        assert!((7.0..=12.0).contains(&h), "{symbol} size {size}: legend marker {h} pt tall, PowerPoint ~10.5 pt");
    }
}

#[test]
fn no_marker_keeps_the_plain_line() {
    for c in [chart(ChartType::LineMarkers, Some("none"), None), chart(ChartType::Line, None, None)] {
        let (_, h) = key_size(&render(c), BLUE);
        assert!((2.5..=4.75).contains(&h), "key {h} pt tall, the 3.5 pt series line only");
    }
}
