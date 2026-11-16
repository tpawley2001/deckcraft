//! A chart's manual plot-area layout (`c:plotArea/c:layout/c:manualLayout`, inner target, edge mode) places
//! the plot at the given fractions of the chart frame. The worker adds the manual-layout cases (see the
//! task spec); the automatic case below pins that charts without one keep their layout.

use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};
use std::sync::Arc;

const SCALE: f64 = 2.0;

fn render(c: Chart) -> Image {
    let mut p = Presentation::default();
    let sh = Shape { id: ShapeId(7), xfrm: Some(Xfrm::new(0.0, 0.0, 640.0, 427.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

#[test]
fn automatic_layout_still_draws_the_plot() {
    let mut c = Chart::sample(ChartType::Column);
    c.legend = None;
    let img = render(c);
    let coloured = (0..img.height).any(|y| {
        (0..img.width).any(|x| {
            let p = img.pixel(x, y);
            p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2]) > 60
        })
    });
    assert!(coloured, "a column chart with no manual layout draws its columns");
}
