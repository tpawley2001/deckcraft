//! A chart's manual plot-area layout (`c:plotArea/c:layout/c:manualLayout`, ECMA-376 Part 1,
//! 21.2.2.95): an inner target in edge mode places the plot (the box inside the axes) at the given
//! fractions of the chart frame; a chart without one, or with an invalid one, keeps its automatic
//! layout.

use deckcraft_model::chart::{ChartType, ManualLayout, ManualLayoutTarget};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};
use std::sync::Arc;

const SCALE: f64 = 2.0;
const W: f64 = 640.0;
const H: f64 = 427.0;

fn render(c: Chart) -> Image {
    let mut p = Presentation::default();
    let sh = Shape { id: ShapeId(7), xfrm: Some(Xfrm::new(0.0, 0.0, W, H)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn column_chart(layout: Option<ManualLayout>) -> Chart {
    let mut c = Chart::sample(ChartType::Column);
    c.legend = None;
    c.title = None;
    c.manual_layout = layout;
    c
}

const CORPUS: ManualLayout = ManualLayout { x: 0.1108, y: 0.3284, width: 0.8824, height: 0.5071, target: ManualLayoutTarget::Inner };

/// The coloured (series) pixels: (x, y) in points.
fn coloured(img: &Image) -> Vec<(f64, f64)> {
    let mut out = vec![];
    for y in 0..img.height {
        for x in 0..img.width {
            let p = img.pixel(x, y);
            if p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2]) > 60 {
                out.push((f64::from(x) / SCALE, f64::from(y) / SCALE));
            }
        }
    }
    out
}

#[test]
fn inner_edge_layout_places_the_plot_at_the_given_fractions() {
    let px = coloured(&render(column_chart(Some(CORPUS))));
    assert!(!px.is_empty(), "the columns are drawn");
    let bottom = px.iter().map(|p| p.1).fold(f64::MIN, f64::max) + 1.0 / SCALE;
    let axis = H * (CORPUS.y + CORPUS.height);
    assert!((bottom - axis).abs() <= 1.0, "the columns stand on the category axis at {axis:.1} pt, got {bottom:.1}");
    let top = px.iter().map(|p| p.1).fold(f64::MAX, f64::min);
    assert!(top >= H * CORPUS.y - 1.0, "no column rises above the plot's top: {top:.1}");
    // The tallest column: the leftmost pixel on its top row.
    let tallest_left = px.iter().filter(|p| p.1 <= top + 0.5).map(|p| p.0).fold(f64::MAX, f64::min);
    let left = W * CORPUS.x;
    assert!(tallest_left > left, "the tallest column starts right of the plot's left edge {left:.1}, got {tallest_left:.1}");
    let x0 = px.iter().map(|p| p.0).fold(f64::MAX, f64::min);
    let x1 = px.iter().map(|p| p.0).fold(f64::MIN, f64::max) + 1.0 / SCALE;
    assert!(x0 >= left - 0.5, "every column inside the plot: {x0:.1}");
    assert!(x1 - x0 <= W * CORPUS.width + 0.5 && x1 <= W * (CORPUS.x + CORPUS.width) + 0.5, "the columns span {x0:.1}..{x1:.1}");
}

#[test]
fn outer_layout_keeps_the_columns_inside_the_rectangle() {
    let outer = ManualLayout { target: ManualLayoutTarget::Outer, ..CORPUS };
    let px = coloured(&render(column_chart(Some(outer))));
    assert!(!px.is_empty());
    let bottom = px.iter().map(|p| p.1).fold(f64::MIN, f64::max) + 1.0 / SCALE;
    // The tick labels sit inside the outer rectangle, so the plot ends above its bottom.
    assert!(bottom < H * (CORPUS.y + CORPUS.height) - 2.0, "{bottom:.1}");
    assert!(px.iter().all(|p| p.0 >= W * CORPUS.x && p.1 >= H * CORPUS.y - 1.0));
}

#[test]
fn without_a_valid_manual_layout_the_automatic_layout_is_unchanged() {
    let auto = render(column_chart(None));
    let auto_px = coloured(&auto);
    // The automatic plot is not the manual one: the columns stand lower than the manual axis.
    let bottom = auto_px.iter().map(|p| p.1).fold(f64::MIN, f64::max) + 1.0 / SCALE;
    assert!(bottom > H * (CORPUS.y + CORPUS.height) + 10.0, "{bottom:.1}");
    for invalid in
        [ManualLayout { width: f64::NAN, ..CORPUS }, ManualLayout { x: 0.5, width: 0.8824, ..CORPUS }, ManualLayout { height: -0.1, ..CORPUS }]
    {
        let img = render(column_chart(Some(invalid)));
        assert!(img.pixels == auto.pixels, "an invalid layout {invalid:?} draws the automatic layout");
    }
}
