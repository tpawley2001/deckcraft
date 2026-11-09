//! A chart's text (title, category and value-axis labels, legend entries) is placed text, laid out
//! where the chart draws it, so the PDF text layer and other consumers of `place_slide` see it.
//! PowerPoint's own PDF export writes chart text as real, searchable text.

use std::sync::Arc;

use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use kurbo::{Point, Rect};

use crate::place_slide;

const FRAME: Rect = Rect::new(100.0, 100.0, 700.0, 400.0);

fn chart() -> Chart {
    let mut c = Chart::sample(ChartType::Column);
    c.title = Some("Quarterly sales".into());
    c.legend = Some("r".into());
    c
}

fn chart_shape(hidden: bool) -> Shape {
    Shape {
        id: ShapeId(900),
        xfrm: Some(Xfrm::new(FRAME.x0, FRAME.y0, FRAME.width(), FRAME.height())),
        kind: ShapeKind::Chart(Box::new(chart())),
        hidden,
        ..Default::default()
    }
}

fn deck(shapes: Vec<Shape>) -> Presentation {
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes = shapes;
    p
}

/// Every placed text on slide 0: (its text, the slide-space origin of its first glyph).
fn texts(p: &Presentation) -> Vec<(String, Point)> {
    place_slide(p, 0)
        .texts
        .iter()
        .filter_map(|t| {
            let g = t.layout.runs.iter().find_map(|r| r.glyphs.first())?;
            Some((t.body.text().trim().to_string(), t.transform * Point::new(g.1, g.2)))
        })
        .filter(|(s, _)| !s.is_empty())
        .collect()
}

fn find<'a>(all: &'a [(String, Point)], want: &str) -> Vec<&'a (String, Point)> {
    all.iter().filter(|(s, _)| s == want).collect()
}

#[test]
fn chart_title_axis_labels_and_legend_are_placed_once() {
    let all = texts(&deck(vec![chart_shape(false)]));
    for want in ["Quarterly sales", "Q1", "Q2", "Q3", "Q4", "Series 1", "Series 2", "Series 3"] {
        assert_eq!(find(&all, want).len(), 1, "{want:?} in {all:?}");
    }
    assert!(!find(&all, "0").is_empty(), "value-axis tick 0 in {all:?}");
}

#[test]
fn chart_text_lies_inside_the_chart_frame() {
    let all = texts(&deck(vec![chart_shape(false)]));
    assert!(!all.is_empty());
    let r = FRAME.inflate(1.0, 1.0);
    for (s, at) in &all {
        assert!(r.contains(*at), "{s:?} at {at:?} outside {FRAME:?}");
    }
}

#[test]
fn categories_run_left_to_right_and_right_legend_top_to_bottom() {
    let all = texts(&deck(vec![chart_shape(false)]));
    let x = |s: &str| find(&all, s)[0].1.x;
    let y = |s: &str| find(&all, s)[0].1.y;
    assert!(x("Q1") < x("Q2") && x("Q2") < x("Q3") && x("Q3") < x("Q4"), "{all:?}");
    assert!(y("Series 1") < y("Series 2") && y("Series 2") < y("Series 3"), "{all:?}");
    // A right legend sits right of the plot's last category label.
    assert!(x("Series 1") > x("Q4"), "{all:?}");
}

#[test]
fn chart_in_a_scaled_group_is_placed_in_the_group_box() {
    // Group at (50,50) 300x150 on the slide whose child space is the chart's 600x300 frame: scale 0.5.
    let group = Shape {
        id: ShapeId(901),
        xfrm: Some(Xfrm::new(50.0, 50.0, 300.0, 150.0)),
        kind: ShapeKind::Group { children: vec![chart_shape(false)], child: Xfrm::new(FRAME.x0, FRAME.y0, FRAME.width(), FRAME.height()) },
        ..Default::default()
    };
    let all = texts(&deck(vec![group]));
    assert_eq!(find(&all, "Q3").len(), 1, "{all:?}");
    let r = Rect::new(49.0, 49.0, 351.0, 201.0);
    for (s, at) in &all {
        assert!(r.contains(*at), "{s:?} at {at:?} outside the group box {r:?}");
    }
}

#[test]
fn hidden_chart_places_no_text() {
    assert!(texts(&deck(vec![chart_shape(true)])).is_empty());
}
