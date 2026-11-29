//! A point data label with its own text (`c:dLbl/c:tx/c:rich`, ECMA-376 Part 1 §21.2.2.215) draws
//! that text instead of the automatic value. The reference is an automatic label showing the same
//! string (the series name, "foobar"), so the two renders must match pixel for pixel.

use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, LabelParts, LabelPiece, PointLabel, Series};
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

fn chart(name: &str, parts: LabelParts, points: Vec<(usize, PointLabel)>) -> Chart {
    let mut c = Chart::sample(ChartType::Scatter);
    c.title = None;
    c.legend = None;
    c.text_size = Some(18.0);
    c.text_color = Some(ColorRef::rgb(Rgba::rgb(0, 0, 0)));
    c.gridlines = false;
    let blue = Fill::solid(ColorRef::rgb(Rgba::rgb(0, 0, 255)));
    c.series = vec![Series {
        name: name.into(),
        x_values: [1.0, 2.0, 3.0].map(Some).to_vec(),
        values: [1.0, 3.0, 2.0].map(Some).to_vec(),
        line: Some(Line { fill: Some(Fill::None), ..Default::default() }),
        marker: Some("circle".to_string()),
        marker_fill: Some(blue),
        data_labels: Some(true),
        label_parts: Some(parts),
        point_labels: points,
        ..Default::default()
    }];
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

fn differing_pixels(a: &Image, b: &Image) -> usize {
    (0..a.height).flat_map(|y| (0..a.width).map(move |x| (x, y))).filter(|&(x, y)| a.pixel(x, y) != b.pixel(x, y)).count()
}

#[test]
fn a_scatter_label_with_its_own_text_draws_that_text_not_the_value() {
    let value = LabelParts { value: true, ..Default::default() };
    let name = LabelParts { series_name: true, ..Default::default() };
    // Every point's label typed as "foobar" in a series named "S".
    let own = PointLabel { text: vec![LabelPiece::Text("foobar".into())], ..Default::default() };
    let typed = render(&chart("S", value.clone(), (0..3).map(|i| (i, own.clone())).collect()));
    // Every point's automatic label is the series name "foobar".
    let reference = render(&chart("foobar", name, Vec::new()));
    // The automatic values 1, 3, 2.
    let values = render(&chart("S", value, Vec::new()));
    assert_eq!(differing_pixels(&typed, &reference), 0, "the typed text draws like an automatic \"foobar\" label");
    assert!(differing_pixels(&typed, &values) > 100, "the typed text replaces the value");
}
