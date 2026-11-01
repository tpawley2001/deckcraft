//! Slide-show hit testing follows each shape's geometry, not its bounding box.

use super::place_slide;
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::{Geom, Presentation, Shape, ShapeId, ShapeKind, Xfrm};

fn deck_with(shapes: Vec<Shape>) -> Presentation {
    let mut p = Presentation::default();
    let s = std::sync::Arc::make_mut(&mut p.slides[0]);
    s.shapes = shapes;
    p
}

fn shape(id: u32, preset: &str, xfrm: Xfrm) -> Shape {
    Shape {
        id: ShapeId(id),
        xfrm: Some(xfrm),
        geom: Geom::Preset { name: preset.into(), adj: vec![] },
        fill: Some(Fill::solid(ColorRef::rgb(deckcraft_color::Rgba::rgb(0x33, 0x66, 0x99)))),
        ..Default::default()
    }
}

/// Whether the only shape of a one-shape deck takes a click at (`x`, `y`) with `tol` points of slack.
fn hit(shape: Shape, x: f64, y: f64, tol: f64) -> bool {
    let placed = place_slide(&deck_with(vec![shape]), 0);
    placed.shapes.first().is_some_and(|s| s.contains(x, y, tol))
}

#[test]
fn a_hexagon_takes_clicks_inside_its_outline_only() {
    let hex = || shape(1, "hexagon", Xfrm::new(100.0, 100.0, 100.0, 80.0));
    assert!(!hit(hex(), 102.0, 102.0, 0.0), "the corner of the box is outside the hexagon");
    assert!(hit(hex(), 150.0, 140.0, 0.0), "the centre is inside");
}

#[test]
fn an_ellipse_takes_clicks_inside_its_outline_only() {
    let ellipse = || shape(1, "ellipse", Xfrm::new(0.0, 0.0, 100.0, 100.0));
    assert!(!hit(ellipse(), 5.0, 5.0, 0.0), "the corner of the box is outside the ellipse");
    assert!(hit(ellipse(), 50.0, 50.0, 0.0), "the centre is inside");
}

#[test]
fn a_shape_without_a_fill_still_takes_clicks_inside_its_outline() {
    let mut ellipse = shape(1, "ellipse", Xfrm::new(0.0, 0.0, 100.0, 100.0));
    ellipse.fill = Some(Fill::None);
    assert!(hit(ellipse, 50.0, 50.0, 0.0));
}

#[test]
fn a_rotated_shape_takes_clicks_where_it_is_drawn() {
    let mut rect = shape(1, "rect", Xfrm::new(0.0, 0.0, 100.0, 20.0));
    if let Some(x) = rect.xfrm.as_mut() {
        x.rot = 90.0;
    }
    assert!(hit(rect.clone(), 50.0, -30.0, 0.0), "above the box, where the turned rectangle is");
    assert!(!hit(rect, 5.0, 10.0, 0.0), "the box's corner, which the turned rectangle leaves");
}

#[test]
fn a_line_takes_clicks_within_its_stroke() {
    let line = || {
        let mut l = shape(1, "line", Xfrm::new(0.0, 0.0, 100.0, 0.0));
        l.fill = Some(Fill::None);
        l.line = Some(Line::solid(ColorRef::rgb(deckcraft_color::Rgba::rgb(0, 0, 0)), 1.0));
        l
    };
    assert!(hit(line(), 50.0, 1.5, 2.0));
    assert!(!hit(line(), 50.0, 6.0, 2.0));
}

#[test]
fn a_shape_in_a_scaled_group_takes_clicks_where_it_is_drawn() {
    let hex = shape(2, "hexagon", Xfrm::new(0.0, 0.0, 100.0, 80.0));
    let group = Shape {
        id: ShapeId(1),
        xfrm: Some(Xfrm::new(0.0, 0.0, 200.0, 160.0)),
        kind: ShapeKind::Group { children: vec![hex], child: Xfrm::new(0.0, 0.0, 100.0, 80.0) },
        ..Default::default()
    };
    let placed = place_slide(&deck_with(vec![group]), 0);
    let child = placed.shapes.iter().find(|s| s.id == ShapeId(2));
    assert!(child.is_some_and(|s| s.contains(100.0, 80.0, 0.0)), "the scaled hexagon's centre");
    assert!(child.is_some_and(|s| !s.contains(4.0, 4.0, 0.0)), "the scaled hexagon's corner");
}

#[test]
fn pictures_and_groups_keep_their_box() {
    let pic = Shape {
        id: ShapeId(1),
        xfrm: Some(Xfrm::new(10.0, 10.0, 100.0, 50.0)),
        kind: ShapeKind::Picture { fill: Default::default() },
        ..Default::default()
    };
    assert!(hit(pic, 12.0, 12.0, 0.0));
    let group = Shape {
        id: ShapeId(1),
        xfrm: Some(Xfrm::new(10.0, 10.0, 100.0, 50.0)),
        kind: ShapeKind::Group { children: vec![], child: Xfrm::default() },
        ..Default::default()
    };
    assert!(hit(group, 12.0, 12.0, 0.0));
}
