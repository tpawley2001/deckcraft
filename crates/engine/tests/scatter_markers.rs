use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{Fill, LayoutType, Line, Shape, ShapeKind, defaults};
use deckcraft_render::RenderOpts;

#[test]
fn explicit_none_hides_scatter_markers() {
    let mut p = defaults::new_presentation(None);
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    p.slides.clear();
    let mut chart = Chart::sample(ChartType::Scatter);
    chart.title = None;
    chart.legend = None;
    chart.series.truncate(1);
    chart.series[0].line = Some(Line { fill: Some(Fill::None), ..Default::default() });
    for (marker, visible) in [(None, true), (Some("none".to_string()), false)] {
        chart.series[0].marker = marker;
        let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
        slide.shapes.push(Shape {
            xfrm: Some(Xfrm::new(0.0, 0.0, 960.0, 540.0)),
            kind: ShapeKind::Chart(Box::new(chart.clone())),
            ..Default::default()
        });
        p.slides = vec![Arc::new(slide)];
        let img = deckcraft_render::render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
        let has_coloured_pixels = (0..img.width).any(|x| {
            (0..img.height).any(|y| {
                let q = img.pixel(x, y);
                q[0].max(q[1]).max(q[2]) - q[0].min(q[1]).min(q[2]) > 60
            })
        });
        assert_eq!(has_coloured_pixels, visible);
    }
}
