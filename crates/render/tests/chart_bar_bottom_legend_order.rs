//! A clustered horizontal bar chart (`c:barDir val="bar"`, `c:grouping val="clustered"`) lists its
//! series reversed in a bottom legend too, as in a side one: PowerPoint's PDF of docx4j
//! `r1-bar-clustered.pptx` / `p4-bar-clustered.pptx` and ShapeCrawler `001 bar chart.pptx` (3 series,
//! `c:legendPos val="b"`) reads "Series 3, Series 2, Series 1" left to right. Stacked and 100% stacked
//! horizontal bars (docx4j `r1-bar-stacked.pptx`, `p4-bar-stacked-100.pptx`) and columns keep Series 1 first.

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, Series};
use deckcraft_model::style::{ColorRef, Fill};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

const SCALE: f64 = 2.0;
const CHART_W: f64 = 480.0;
const CHART_H: f64 = 360.0;
const COLOURS: [Rgba; 3] =
    [Rgba { r: 0x20, g: 0x40, b: 0xD0, a: 255 }, Rgba { r: 0xD0, g: 0x20, b: 0x30, a: 255 }, Rgba { r: 0x20, g: 0xB0, b: 0x40, a: 255 }];

fn chart(kind: ChartType, legend: &str) -> Chart {
    let mut c = Chart::sample(kind);
    c.title = None;
    c.gridlines = false;
    c.legend = Some(legend.into());
    c.categories = vec!["Foo".into(), "Bar".into(), "Baz".into()];
    c.y_min = Some(0.0);
    c.y_max = Some(10.0);
    c.series = COLOURS
        .iter()
        .enumerate()
        .map(|(i, col)| Series {
            name: format!("Series {}", i + 1),
            values: vec![Some(6.0); 3],
            fill: Some(Fill::solid(ColorRef::rgb(*col))),
            ..Default::default()
        })
        .collect();
    c
}

fn render(c: Chart) -> Image {
    let sh = Shape { id: ShapeId(7), xfrm: Some(Xfrm::new(0.0, 0.0, CHART_W, CHART_H)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn is(img: &Image, x: u32, y: u32, c: Rgba) -> bool {
    let p = img.pixel(x, y);
    p[0].abs_diff(c.r) <= 3 && p[1].abs_diff(c.g) <= 3 && p[2].abs_diff(c.b) <= 3
}

/// Centroid x in points of colour `c` in the bottom band (y fractions 0.85..1.0) of the chart: the legend.
fn legend_x(img: &Image, c: Rgba) -> f64 {
    let y0 = (CHART_H * 0.85 * SCALE) as u32;
    let y1 = ((CHART_H * SCALE) as u32).min(img.height);
    let (mut sx, mut n) = (0.0, 0.0);
    for y in y0..y1 {
        for x in 0..img.width {
            if is(img, x, y, c) {
                sx += f64::from(x);
                n += 1.0;
            }
        }
    }
    assert!(n > 0.0, "legend key {c:?} not drawn in the bottom band");
    sx / n / SCALE
}

fn keys(kind: ChartType) -> Vec<f64> {
    let img = render(chart(kind, "b"));
    COLOURS.iter().map(|c| legend_x(&img, *c)).collect()
}

#[test]
fn clustered_bar_bottom_legend_lists_series_reversed() {
    let xs = keys(ChartType::Bar);
    assert!(xs[2] + 5.0 < xs[1] && xs[1] + 5.0 < xs[0], "legend key x {xs:?}: PowerPoint lists Series 3 first (left), Series 1 last");
}

#[test]
fn stacked_bar_bottom_legend_keeps_series_order() {
    for kind in [ChartType::StackedBar, ChartType::PercentBar] {
        let xs = keys(kind);
        assert!(xs[0] + 5.0 < xs[1] && xs[1] + 5.0 < xs[2], "{kind:?} legend key x {xs:?}: Series 1 first");
    }
}

#[test]
fn column_bottom_legend_keeps_series_order() {
    let xs = keys(ChartType::Column);
    assert!(xs[0] + 5.0 < xs[1] && xs[1] + 5.0 < xs[2], "column legend key x {xs:?}: Series 1 first");
}
