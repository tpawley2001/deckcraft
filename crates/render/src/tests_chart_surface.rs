//! Surface charts (ECMA-376 Part 1 §21.2.2.203/204, issue #2420) are drawn as value bands over a
//! category x series grid, not as one line per series.

use std::sync::Arc;

use deckcraft_model::chart::{ChartType, View3d};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};

use crate::{RenderOpts, render_slide};

fn deck(view3d: Option<View3d>) -> Presentation {
    let mut p = Presentation::default();
    let mut c = Chart::sample(ChartType::Surface);
    c.title = None;
    c.legend = None;
    c.view3d = view3d;
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(100.0, 100.0, 600.0, 300.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

fn is_white(px: [u8; 4]) -> bool {
    px[0] > 245 && px[1] > 245 && px[2] > 245
}

#[test]
fn a_contour_chart_covers_its_plot_area_with_value_bands() {
    let img = render_slide(&deck(None), 0, &RenderOpts { scale: 1.0, ..Default::default() });
    // A 7 x 5 grid over the middle of the chart, well inside the plot area and clear of the axis labels.
    let mut white = 0;
    let mut colours = std::collections::HashSet::new();
    for i in 0..7 {
        for j in 0..5 {
            let px = img.pixel(280 + i * 40, 180 + j * 30);
            if is_white(px) {
                white += 1;
            } else {
                colours.insert([px[0] / 16, px[1] / 16, px[2] / 16]);
            }
        }
    }
    assert!(white <= 2, "{white} of 35 samples are white: the plot area is not filled with bands");
    // The sample data runs from 1.9 to 5.1, so it spans several bands of the automatic major unit.
    assert!(colours.len() >= 2, "only one band colour: {colours:?}");
}

#[test]
fn a_3d_surface_chart_draws_a_filled_surface() {
    let view = View3d { rot_x: 15.0, rot_y: 20.0, perspective: 30.0, ..Default::default() };
    let img = render_slide(&deck(Some(view)), 0, &RenderOpts { scale: 1.0, ..Default::default() });
    let mut filled = 0;
    let mut colours = std::collections::HashSet::new();
    for i in 0..7 {
        for j in 0..5 {
            let px = img.pixel(280 + i * 40, 180 + j * 30);
            if !is_white(px) {
                filled += 1;
                colours.insert([px[0] / 16, px[1] / 16, px[2] / 16]);
            }
        }
    }
    // Lines alone would leave the middle of the chart nearly all white.
    assert!(filled >= 15, "only {filled} of 35 samples are drawn on: no surface");
    assert!(colours.len() >= 2, "only one colour: {colours:?}");
}
