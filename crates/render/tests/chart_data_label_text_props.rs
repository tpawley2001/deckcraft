//! Data labels drawn with their own text properties (`c:dLbls/c:txPr`, ECMA-376 Part 1
//! §21.2.2.216, read into `Series::label_text`): a size replaces the automatic data label size
//! and a colour the chart's text colour.
//!
//! Label ink = the ink of a render with labels on minus the same chart with labels off.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_model::chart::{AxisLabelText, ChartType, Series};
use deckcraft_model::style::{ColorRef, Fill};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

fn chart(labels: bool, text: AxisLabelText) -> Chart {
    let mut c = Chart::sample(ChartType::Column);
    c.title = None;
    c.legend = None;
    c.gridlines = false;
    c.text_size = Some(10.0);
    c.text_color = Some(ColorRef::rgb(Rgba::rgb(0, 0, 0)));
    c.series = vec![Series {
        name: "S".into(),
        values: [2.0, 3.0, 1.0].map(Some).to_vec(),
        fill: Some(Fill::solid(ColorRef::rgb(Rgba::rgb(0, 0, 255)))),
        data_labels: Some(labels),
        label_text: text,
        ..Default::default()
    }];
    c.categories = vec!["A".into(), "B".into(), "C".into()];
    c
}

fn render(c: &Chart) -> Image {
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes = vec![Shape {
        id: ShapeId(900),
        xfrm: Some(Xfrm::new(60.0, 60.0, 600.0, 400.0)),
        kind: ShapeKind::Chart(Box::new(c.clone())),
        ..Default::default()
    }];
    render_slide(&p, 0, &RenderOpts { scale: 2.0, ..Default::default() })
}

/// (pixels that differ from `off`, of those the red ones).
fn label_ink(on: &Image, off: &Image) -> (usize, usize) {
    let (mut ink, mut red) = (0, 0);
    for y in 0..on.height {
        for x in 0..on.width {
            let (a, b) = (on.pixel(x, y), off.pixel(x, y));
            if a.iter().zip(b.iter()).any(|(p, q)| p.abs_diff(*q) > 60) {
                ink += 1;
                if a[0] > 180 && a[1] < 90 && a[2] < 90 {
                    red += 1;
                }
            }
        }
    }
    (ink, red)
}

#[test]
fn labels_take_their_own_size_and_colour() {
    let props = AxisLabelText { size: Some(20.0), color: Some(ColorRef::rgb(Rgba::rgb(0xFF, 0, 0))), ..Default::default() };
    let off = render(&chart(false, AxisLabelText::default()));
    let (plain, plain_red) = label_ink(&render(&chart(true, AxisLabelText::default())), &off);
    let off_props = render(&chart(false, props.clone()));
    let (own, own_red) = label_ink(&render(&chart(true, props)), &off_props);
    assert!(plain > 0 && plain_red == 0, "automatic labels are drawn in the chart's text colour: {plain} {plain_red}");
    assert!(own > plain * 2, "20 pt labels have more ink than automatic 9 pt ones: {own} vs {plain}");
    assert!(own_red * 2 > own, "the labels are red: {own_red} of {own}");
}
