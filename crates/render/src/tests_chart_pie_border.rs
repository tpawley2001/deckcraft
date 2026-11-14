//! The line between flat pie slices: none for chart styles 1-16 (style 2 is the default), a 1 pt
//! white line for the later styles, and the series' own `c:spPr/a:ln` whenever the file gives one.

use std::sync::Arc;

use deckcraft_model::chart::ChartType;
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};

use crate::{RenderOpts, render_slide};

const SCALE: f64 = 2.0;

/// White pixels on the 12 o'clock edge between the last and the first slice, 60 pt above the
/// centre of a pie drawn alone (no title, no legend) in a 320 x 320 pt frame at (100, 100).
fn edge_whites(style: u32, line: Option<Line>) -> usize {
    let mut p = Presentation::default();
    let mut c = Chart::sample(ChartType::Pie);
    c.series.truncate(1);
    c.series[0].values = vec![Some(8.2), Some(3.2), Some(1.4), Some(1.2)];
    c.series[0].fill = None;
    c.series[0].line = line;
    c.vary_colors = true;
    c.style = style;
    c.title = None;
    c.legend = None;
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(100.0, 100.0, 320.0, 320.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    let img = render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let (cx, cy) = (260.0, 260.0);
    let y = ((cy - 60.0) * SCALE) as u32;
    (((cx - 10.0) * SCALE) as u32..((cx + 10.0) * SCALE) as u32)
        .filter(|&x| {
            let px = img.pixel(x, y);
            px[0] > 230 && px[1] > 230 && px[2] > 230
        })
        .count()
}

#[test]
fn styles_1_to_16_draw_no_slice_border() {
    assert_eq!(edge_whites(2, None), 0);
    assert_eq!(edge_whites(16, None), 0);
}

#[test]
fn later_styles_keep_the_white_slice_border() {
    assert!(edge_whites(26, None) > 0);
}

#[test]
fn an_explicit_line_is_drawn_whatever_the_style() {
    let white = Line { fill: Some(Fill::Solid { color: ColorRef::rgb(deckcraft_color::Rgba::WHITE) }), width: Some(2.0), ..Default::default() };
    assert!(edge_whites(2, Some(white)) > 0);
    let none = Line { fill: Some(Fill::None), ..Default::default() };
    assert_eq!(edge_whites(26, Some(none)), 0);
}
