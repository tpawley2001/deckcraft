//! Chart text drawn at the element's own properties: a legend with its own `c:txPr` size is drawn
//! at that size, not the axes' (PowerPoint's PDF: a 7 pt legend in a chart with 11.97 pt axes is
//! drawn at 7 pt), and a scatter label that shows the category name shows the point's X value
//! before its Y value ("82, 8.5").
#![allow(clippy::unwrap_used, clippy::expect_used)]

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, LabelParts, Series};
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

const SCALE: f64 = 4.0;
const CHART_W: f64 = 480.0;
const BLUE: Rgba = Rgba { r: 0x30, g: 0x50, b: 0xC0, a: 255 };

fn render(c: Chart) -> Image {
    let sh = Shape { id: ShapeId(7), xfrm: Some(Xfrm::new(0.0, 0.0, CHART_W, 360.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn dark(img: &Image, x: u32, y: u32) -> bool {
    let p = img.pixel(x, y);
    p[0].max(p[1]).max(p[2]) < 110
}

/// A column chart with blank categories (no category labels), no title or gridlines and a right
/// legend with one long entry; the chart's text size is `text`, the legend's own `legend`.
fn legend_chart(text: f64, legend: Option<f64>) -> Chart {
    let mut c = Chart::sample(ChartType::Column);
    c.title = None;
    c.gridlines = false;
    c.legend = Some("r".into());
    c.text_size = Some(text);
    c.legend_text_size = legend;
    c.categories = vec![String::new()];
    c.y_min = Some(0.0);
    c.y_max = Some(1.0);
    c.series = vec![Series {
        name: "Quarterly revenue".into(),
        values: vec![None],
        fill: Some(Fill::solid(ColorRef::rgb(BLUE))),
        line: Some(Line::none()),
        ..Default::default()
    }];
    c
}

/// Width in points of the dark (text) ink in the chart's right half: the legend entry's text.
fn legend_text_width(img: &Image) -> f64 {
    let x0 = (CHART_W * 0.5 * SCALE) as u32;
    let w = ((CHART_W * SCALE) as u32).min(img.width);
    let cols: Vec<u32> = (x0..w).filter(|&x| (0..img.height).any(|y| dark(img, x, y))).collect();
    assert!(!cols.is_empty(), "no legend text drawn");
    f64::from(cols[cols.len() - 1] - cols[0] + 1) / SCALE
}

#[test]
fn legend_is_drawn_at_its_own_size() {
    let own = legend_text_width(&render(legend_chart(18.0, Some(9.0))));
    let small = legend_text_width(&render(legend_chart(9.0, None)));
    assert!((own - small).abs() <= 1.0, "a 9 pt legend in an 18 pt chart is {own} pt wide; the same legend in a 9 pt chart {small} pt");
}

#[test]
fn legend_without_its_own_size_follows_the_chart() {
    let big = legend_text_width(&render(legend_chart(18.0, None)));
    let small = legend_text_width(&render(legend_chart(9.0, None)));
    assert!(big > small * 1.8, "18 pt legend {big} pt vs 9 pt legend {small} pt");
}

fn scatter(parts: LabelParts) -> Chart {
    let mut c = Chart::sample(ChartType::Scatter);
    c.title = None;
    c.legend = None;
    c.gridlines = false;
    c.text_size = Some(18.0);
    c.data_labels = true;
    c.label_parts = Some(parts);
    c.series.truncate(1);
    c.series[0].x_values = vec![Some(82.0)];
    c.series[0].values = vec![Some(8.5)];
    c.series[0].number_format = Some("0.0".into());
    c.y_min = Some(0.0);
    c.y_max = Some(20.0);
    c
}

#[test]
fn scatter_label_with_the_category_name_shows_x_then_y() {
    let value = LabelParts { value: true, ..Default::default() };
    let both = LabelParts { category: true, value: true, ..Default::default() };
    let (a, b) = (render(scatter(value)), render(scatter(both)));
    // Columns where the two renders differ: the label text, "8.5" against "82, 8.5".
    let cols: Vec<u32> = (0..a.width).filter(|&x| (0..a.height).any(|y| a.pixel(x, y) != b.pixel(x, y))).collect();
    assert!(!cols.is_empty(), "the category name changed nothing: the X value is missing from the label");
    let span = f64::from(cols[cols.len() - 1] - cols[0] + 1) / SCALE;
    // "82, 8.5" at the labels' size is over 40 pt wide at 18 pt chart text.
    assert!(span >= 30.0, "the label changed over only {span} pt");
}

#[test]
fn value_only_scatter_label_is_drawn() {
    let value = LabelParts { value: true, ..Default::default() };
    let on = render(scatter(value.clone()));
    let mut off = scatter(value);
    off.data_labels = false;
    let off = render(off);
    let differs = (0..on.width).any(|x| (0..on.height).any(|y| on.pixel(x, y) != off.pixel(x, y)));
    assert!(differs, "a value-only scatter label is drawn");
}
