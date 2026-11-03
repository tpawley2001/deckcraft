//! Line-chart markers are drawn in their own symbol and size. Series without a symbol of their
//! own get PowerPoint's automatic markers: a diamond, a square, then a triangle (measured on
//! PowerPoint's PDF of a line chart with `c:marker val="1"`), 7 pt, outlined in the series colour
//! at the series' line width (2.25 pt by default): the automatic diamond measures 10.25 pt tall.

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, Series};
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

const SCALE: f64 = 4.0;
const COLS: [Rgba; 3] =
    [Rgba { r: 0xC0, g: 0x30, b: 0x30, a: 255 }, Rgba { r: 0x30, g: 0x50, b: 0xC0, a: 255 }, Rgba { r: 0x20, g: 0xA0, b: 0x40, a: 255 }];

/// One category; series `i` at value `i + 1` so the markers sit apart, coloured `COLS[i]`.
fn chart(series: &[(Option<&str>, Option<f64>, Option<f64>)]) -> Chart {
    let mut c = Chart::sample(ChartType::LineMarkers);
    c.title = None;
    c.legend = None;
    c.gridlines = false;
    c.y_hidden = true;
    c.categories = vec![String::new()];
    c.y_min = Some(0.0);
    c.y_max = Some(series.len() as f64 + 1.0);
    c.series = series
        .iter()
        .enumerate()
        .map(|(i, (symbol, size, line_w))| Series {
            name: format!("Series {}", i + 1),
            values: vec![Some(i as f64 + 1.0)],
            line: line_w.map(|w| Line::solid(ColorRef::rgb(COLS[i]), w)),
            fill: Some(Fill::solid(ColorRef::rgb(COLS[i]))),
            marker: symbol.map(String::from),
            marker_size: *size,
            ..Default::default()
        })
        .collect();
    c
}

fn render(c: Chart) -> Image {
    let sh = Shape { id: ShapeId(7), xfrm: Some(Xfrm::new(0.0, 0.0, 480.0, 400.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn is(img: &Image, x: u32, y: u32, c: Rgba) -> bool {
    let p = img.pixel(x, y);
    p[0].abs_diff(c.r) <= 2 && p[1].abs_diff(c.g) <= 2 && p[2].abs_diff(c.b) <= 2
}

/// The bounding box (x0, y0, x1, y1) of pixels of colour `c`.
fn extent(img: &Image, c: Rgba) -> (f64, f64, f64, f64) {
    let pts: Vec<(u32, u32)> = (0..img.height).flat_map(|y| (0..img.width).map(move |x| (x, y))).filter(|(x, y)| is(img, *x, *y, c)).collect();
    assert!(!pts.is_empty(), "no marker in {c:?}");
    let f = |v: Option<u32>| f64::from(v.expect("pixels"));
    (f(pts.iter().map(|p| p.0).min()), f(pts.iter().map(|p| p.1).min()), f(pts.iter().map(|p| p.0).max()), f(pts.iter().map(|p| p.1).max()))
}

/// Whether the marker in colour `c` is filled at (fx, fy), as fractions of its half-extent from its
/// centre (y down).
fn filled_at(img: &Image, c: Rgba, fx: f64, fy: f64) -> bool {
    let (x0, y0, x1, y1) = extent(img, c);
    let (cx, cy, hw, hh) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, (x1 - x0) / 2.0, (y1 - y0) / 2.0);
    is(img, (cx + fx * hw).round() as u32, (cy + fy * hh).round() as u32, c)
}

#[derive(Debug, PartialEq)]
enum Mark {
    Diamond,
    Square,
    Triangle,
    Circle,
}

fn shape_of(img: &Image, c: Rgba) -> Mark {
    let at = |fx, fy| filled_at(img, c, fx, fy);
    assert!(at(0.0, 0.0), "marker centre filled");
    if at(0.8, 0.8) && at(-0.8, -0.8) {
        Mark::Square
    } else if at(0.8, 0.85) && at(-0.8, 0.85) && !at(-0.6, -0.6) && !at(0.6, -0.6) {
        Mark::Triangle
    } else if !at(0.6, 0.6) && !at(-0.6, -0.6) && at(0.85, 0.0) && at(0.0, -0.85) {
        Mark::Diamond
    } else if at(0.6, 0.6) && at(-0.6, -0.6) && !at(0.85, 0.85) {
        Mark::Circle
    } else {
        panic!("unrecognised marker shape in {c:?}")
    }
}

#[test]
fn automatic_markers_are_diamond_square_triangle_by_series() {
    let img = render(chart(&[(None, None, Some(0.25)), (None, None, Some(0.25)), (None, None, Some(0.25))]));
    assert_eq!(shape_of(&img, COLS[0]), Mark::Diamond);
    assert_eq!(shape_of(&img, COLS[1]), Mark::Square);
    assert_eq!(shape_of(&img, COLS[2]), Mark::Triangle);
}

#[test]
fn explicit_symbols_are_drawn() {
    let img = render(chart(&[(Some("square"), None, Some(0.25)), (Some("triangle"), None, Some(0.25)), (Some("circle"), None, Some(0.25))]));
    assert_eq!(shape_of(&img, COLS[0]), Mark::Square);
    assert_eq!(shape_of(&img, COLS[1]), Mark::Triangle);
    assert_eq!(shape_of(&img, COLS[2]), Mark::Circle);
}

#[test]
fn automatic_diamond_measures_as_in_powerpoint() {
    // Default line width (2.25 pt): PowerPoint's automatic diamond is 10.25 pt tall.
    let img = render(chart(&[(None, None, None)]));
    let (_, y0, _, y1) = extent(&img, COLS[0]);
    let h = (y1 - y0 + 1.0) / SCALE;
    assert!((9.5..=11.0).contains(&h), "automatic diamond {h} pt tall, PowerPoint 10.25");
}

#[test]
fn marker_size_sets_the_symbol_box() {
    // A square of size s with a 0.25 pt outline spans s + 0.25 pt.
    for (size, lo, hi) in [(20.0, 19.5, 21.5), (6.0, 5.5, 7.5)] {
        let img = render(chart(&[(Some("square"), Some(size), Some(0.25))]));
        let (x0, _, x1, _) = extent(&img, COLS[0]);
        let w = (x1 - x0 + 1.0) / SCALE;
        assert!((lo..=hi).contains(&w), "size {size}: square {w} pt wide");
    }
}
