//! Shapes drawn on a chart (`c:userShapes`) are drawn above it, placed by fractions of the chart's
//! frame, as PowerPoint draws them.
use crate::{RenderOpts, render_slide};
use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, ChartUserShape};
use deckcraft_model::style::{ColorRef, Fill};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use std::sync::Arc;

/// The slide rendered at scale 1 with a 400 x 300 pt chart frame at (40, 40).
fn render(c: Chart) -> impl Fn(f64, f64) -> [u8; 4] {
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes =
        vec![Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(40.0, 40.0, 400.0, 300.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() }];
    let img = render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    // The pixel at a fraction of the chart frame.
    move |fx, fy| img.pixel((40.0 + fx * 400.0) as u32, (40.0 + fy * 300.0) as u32)
}

fn red(px: [u8; 4]) -> bool {
    px[0] > 200 && px[1] < 60 && px[2] < 60
}

#[test]
fn a_user_shape_is_drawn_over_the_chart_at_its_frame_fractions() {
    let plain = Chart::sample(ChartType::Column);
    let mut c = plain.clone();
    let shape = Shape { id: ShapeId(901), fill: Some(Fill::Solid { color: ColorRef::rgb(Rgba::rgb(255, 0, 0)) }), ..Default::default() };
    c.user_shapes.push(ChartUserShape { x: 0.5, y: 0.5, width: 0.25, height: 0.25, shape });
    assert!(!red(render(plain)(0.625, 0.625)), "the chart alone is not red there");
    let px = render(c);
    assert!(red(px(0.625, 0.625)), "the shape's centre is red: {:?}", px(0.625, 0.625));
    assert!(!red(px(0.9, 0.9)), "outside the shape is not red: {:?}", px(0.9, 0.9));
}
