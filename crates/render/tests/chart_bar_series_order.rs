//! On a clustered horizontal bar chart (`c:barDir val="bar"`, ECMA-376 Part 1 §21.2.2.17) PowerPoint places
//! the series inside each category in the same direction as the categories: Series 1 nearest the axis
//! origin (lowest), the last series at the top. Its legend lists the series in reverse (last series at the
//! top) so the keys read in the same order as the bars. Observed on PowerPoint's PDF of a 3 x 3 clustered
//! bar chart with the legend on the right. Column charts keep Series 1 first on both counts.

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

fn chart(kind: ChartType) -> Chart {
    let mut c = Chart::sample(kind);
    c.title = None;
    c.gridlines = false;
    c.legend = Some("r".into());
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

/// Centroid (x, y) in points of colour `c` between x fractions `from..to` of the chart width.
fn centroid(img: &Image, c: Rgba, from: f64, to: f64) -> (f64, f64) {
    let x0 = (CHART_W * from * SCALE) as u32;
    let x1 = ((CHART_W * to * SCALE) as u32).min(img.width);
    let y1 = ((CHART_H * SCALE) as u32).min(img.height);
    let (mut sx, mut sy, mut n) = (0.0, 0.0, 0.0);
    for y in 0..y1 {
        for x in x0..x1 {
            if is(img, x, y, c) {
                sx += f64::from(x);
                sy += f64::from(y);
                n += 1.0;
            }
        }
    }
    assert!(n > 0.0, "colour {c:?} not drawn between {from} and {to} of the width");
    (sx / n / SCALE, sy / n / SCALE)
}

/// The legend sits right of 72 % of the width: the plot (and its bars) is left of it.
const PLOT: (f64, f64) = (0.0, 0.72);
const LEGEND: (f64, f64) = (0.72, 1.0);

#[test]
fn clustered_bar_series_run_upward() {
    let img = render(chart(ChartType::Bar));
    let ys: Vec<f64> = COLOURS.iter().map(|c| centroid(&img, *c, PLOT.0, PLOT.1).1).collect();
    assert!(ys[0] > ys[1] + 1.0 && ys[1] > ys[2] + 1.0, "bar centroids y {ys:?}: PowerPoint draws Series 1 lowest, Series 3 highest");
}

#[test]
fn clustered_bar_legend_lists_series_reversed() {
    let img = render(chart(ChartType::Bar));
    let ys: Vec<f64> = COLOURS.iter().map(|c| centroid(&img, *c, LEGEND.0, LEGEND.1).1).collect();
    assert!(ys[2] + 5.0 < ys[1] && ys[1] + 5.0 < ys[0], "legend key y {ys:?}: PowerPoint lists Series 3 at the top, Series 1 at the bottom");
}

#[test]
fn column_chart_order_unchanged() {
    let img = render(chart(ChartType::Column));
    let xs: Vec<f64> = COLOURS.iter().map(|c| centroid(&img, *c, PLOT.0, PLOT.1).0).collect();
    assert!(xs[0] + 1.0 < xs[1] && xs[1] + 1.0 < xs[2], "column centroids x {xs:?}: Series 1 leftmost");
    let ys: Vec<f64> = COLOURS.iter().map(|c| centroid(&img, *c, LEGEND.0, LEGEND.1).1).collect();
    assert!(ys[0] + 5.0 < ys[1] && ys[1] + 5.0 < ys[2], "column legend key y {ys:?}: Series 1 at the top");
}
