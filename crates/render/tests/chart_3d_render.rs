//! 3-D column charts render as boxes on a 3-D plot: a top face darker than the series colour,
//! a side face darker still, and with `grouping=standard` each series in a row further back. A 2-D
//! column chart renders as it did before 3-D charts were drawn.

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, Series, View3d};
use deckcraft_model::style::{ColorRef, Fill};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

const RED: Rgba = Rgba { r: 0xC0, g: 0x30, b: 0x30, a: 255 };
const BLUE: Rgba = Rgba { r: 0x30, g: 0x50, b: 0xC0, a: 255 };

fn chart(values: &[(f64, Rgba)], view: Option<View3d>) -> Chart {
    let mut c = Chart::sample(ChartType::Column);
    c.title = None;
    c.legend = None;
    c.gridlines = false;
    c.y_hidden = true;
    c.categories = vec![String::new()];
    c.y_min = Some(0.0);
    c.y_max = Some(1.0);
    c.series = values
        .iter()
        .enumerate()
        .map(|(i, (v, f))| Series {
            name: format!("Series {}", i + 1),
            values: vec![Some(*v)],
            fill: Some(Fill::solid(ColorRef::rgb(*f))),
            ..Default::default()
        })
        .collect();
    c.view3d = view;
    c
}

fn render(c: Chart) -> Image {
    let sh = Shape { id: ShapeId(7), xfrm: Some(Xfrm::new(0.0, 0.0, 960.0, 540.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() })
}

fn is(img: &Image, x: u32, y: u32, c: Rgba) -> bool {
    let p = img.pixel(x, y);
    p[0].abs_diff(c.r) <= 2 && p[1].abs_diff(c.g) <= 2 && p[2].abs_diff(c.b) <= 2
}

/// The bounding box (x0, y0, x1, y1) of pixels of colour `c`, and how many there are.
fn extent(img: &Image, c: Rgba) -> Option<((u32, u32, u32, u32), usize)> {
    let pts: Vec<(u32, u32)> = (0..img.height).flat_map(|y| (0..img.width).map(move |x| (x, y))).filter(|(x, y)| is(img, *x, *y, c)).collect();
    let x0 = pts.iter().map(|p| p.0).min()?;
    let x1 = pts.iter().map(|p| p.0).max()?;
    let y0 = pts.iter().map(|p| p.1).min()?;
    let y1 = pts.iter().map(|p| p.1).max()?;
    Some(((x0, y0, x1, y1), pts.len()))
}

#[test]
fn a_3d_column_has_a_darker_top_and_a_darker_still_side() {
    let img = render(chart(&[(1.0, RED)], Some(View3d::default())));
    let ((x0, y0, x1, y1), n) = extent(&img, RED).expect("the front face is drawn in the series colour");
    assert!(n > 1000, "a sizeable front face: {n}");
    let (cx, cy) = ((x0 + x1) / 2, (y0 + y1) / 2);
    // Up from the middle of the front face to its top edge, then a little further.
    let mut y = cy;
    while y > 0 && is(&img, cx, y, RED) {
        y -= 1;
    }
    let top = img.pixel(cx, y.saturating_sub(3));
    assert!(top[0] < RED.r && top[1] < RED.g && top[2] < RED.b, "above the front face, a darker shade: {top:?}");
    assert!(top[0] > top[2], "still the series' hue, not the background: {top:?}");
    // Right from the middle of the front face to its right edge, then a little further.
    let mut x = cx;
    while x + 1 < img.width && is(&img, x, cy, RED) {
        x += 1;
    }
    let side = img.pixel(x + 3, cy);
    assert!(side[0] < top[0] && side[1] < top[1] && side[2] < top[2], "right of the front face, darker than the top: {side:?}");
    assert!(side[0] > side[2], "still the series' hue: {side:?}");
}

/// FNV-1a over the pixels: stable across platforms and Rust versions.
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

#[test]
fn a_2d_column_chart_renders_as_before() {
    let img = render(chart(&[(1.0, RED)], None));
    // The chart draws no text, so the hash doesn't depend on fonts. Taken on the commit before
    // 3-D charts were drawn; retaken when axis lines were snapped to device pixels (the category
    // axis line moved from two half-covered rows to one crisp row; no other pixel changed); and
    // when the automatic layout took PowerPoint's padding (the plot grew, the bar with it).
    assert_eq!(fnv(&img.pixels), 0xAAAF_1678_A8EE_EA91, "2-D column chart pixels changed");
    let ((x0, y0, x1, y1), n) = extent(&img, RED).expect("the bar");
    assert_eq!(n as u32, (x1 - x0 + 1) * (y1 - y0 + 1), "a flat 2-D bar is one rectangle");
}

#[test]
fn standard_grouping_puts_the_second_series_behind_the_first() {
    let view = View3d { series_rows: true, ..Default::default() };
    let both = render(chart(&[(0.8, RED), (0.8, BLUE)], Some(view.clone())));
    let ((r0, ry0, r1, _), _) = extent(&both, RED).expect("series 1");
    let ((b0, by0, b1, _), shown) = extent(&both, BLUE).expect("series 2");
    assert!(by0 < ry0, "series 2 is drawn higher: top {by0} vs {ry0}");
    assert!(b1 > r1 && b0 > r0, "and further right: {b0}..{b1} vs {r0}..{r1}");
    // With series 1 unfilled, more of series 2 shows: series 1 hid part of it.
    let mut c = chart(&[(0.8, RED), (0.8, BLUE)], Some(view));
    c.series[0].fill = Some(Fill::None);
    let alone = render(c);
    let (_, unhidden) = extent(&alone, BLUE).expect("series 2 alone");
    assert!(unhidden > shown + 100, "series 1 stands in front of series 2: {shown} shown, {unhidden} without it");
}
