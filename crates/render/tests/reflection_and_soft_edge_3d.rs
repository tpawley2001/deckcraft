//! Two shape-effect rules measured from PowerPoint's own PDF export:
//!
//! 1. A shape with a 3-D bevel (`a:sp3d` + `a:bevelT`, ECMA-376 Part 1, 20.1.5) draws no soft edge
//!    (`a:softEdge`, 20.1.8.53): the shape, its bevel and its outline stay crisp, and a bevelled
//!    line stays visible.
//! 2. A reflection with `rotWithShape="0"` (20.1.8.50) is mirrored on the slide: the shape as drawn
//!    (rotated) is mirrored about the bottom of its page-space bounding box, moved down by `dist`,
//!    and fades down the page over that box's height.

use deckcraft_color::Rgba;
use deckcraft_model::style::{Fill, Line, Reflection};
use deckcraft_model::{ColorRef, Effects, Geom, Presentation, Shape, ShapeId, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};

const BEVEL: &str = r#"<a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d><a:bevelT/></a:sp3d>"#;

fn render(shapes: Vec<Shape>) -> impl Fn(u32, u32) -> [u8; 3] {
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = shapes;
    let img = render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    move |x, y| {
        let px = img.pixel(x, y);
        [px[0], px[1], px[2]]
    }
}

fn rect(xfrm: Xfrm, fill: Rgba, effects: Effects) -> Shape {
    Shape {
        id: ShapeId(1),
        xfrm: Some(xfrm),
        geom: Geom::Preset { name: "rect".into(), adj: vec![] },
        fill: Some(Fill::solid(ColorRef::rgb(fill))),
        line: Some(Line { fill: Some(Fill::None), ..Default::default() }),
        effects: Some(effects),
        ..Default::default()
    }
}

fn near(a: [u8; 3], b: [u8; 3], tol: i32) -> bool {
    a.iter().zip(b).all(|(&x, y)| (i32::from(x) - i32::from(y)).abs() <= tol)
}

#[test]
fn a_bevelled_shape_draws_the_same_with_or_without_a_soft_edge() {
    let fill = Rgba::rgb(79, 129, 189);
    let x = Xfrm::new(100.0, 100.0, 240.0, 120.0);
    let bevel = |soft: Option<f64>| Effects { soft_edge: soft, raw3d: Some(BEVEL.to_string()), ..Default::default() };
    let soft = render(vec![rect(x, fill, bevel(Some(5.0)))]);
    let crisp = render(vec![rect(x, fill, bevel(None))]);
    // 1 pt inside each edge, and the centre.
    for (px, py) in [(220, 100), (100, 160), (339, 160), (220, 219), (220, 160)] {
        assert!(near(soft(px, py), crisp(px, py), 3), "({px},{py}): soft edge {:?} vs none {:?}", soft(px, py), crisp(px, py));
    }
}

#[test]
fn a_shape_without_a_bevel_still_fades_its_soft_edge() {
    let x = Xfrm::new(100.0, 100.0, 240.0, 120.0);
    let px = render(vec![rect(x, Rgba::rgb(0, 0, 0), Effects { soft_edge: Some(5.0), ..Default::default() })]);
    let edge = px(220, 100);
    assert!(edge.iter().all(|&c| c > 200), "the soft edge should be nearly transparent at the outline: {edge:?}");
    let inside = px(220, 160);
    assert!(inside.iter().all(|&c| c < 10), "opaque inside: {inside:?}");
}

#[test]
fn a_bevelled_line_with_a_soft_edge_stays_visible() {
    let line = |soft: Option<f64>| Shape {
        id: ShapeId(2),
        xfrm: Some(Xfrm::new(100.0, 200.0, 200.0, 0.0)),
        geom: Geom::Preset { name: "line".into(), adj: vec![] },
        fill: None,
        line: Some(Line { fill: Some(Fill::solid(ColorRef::rgb(Rgba::rgb(0, 0, 0)))), width: Some(2.0), ..Default::default() }),
        effects: Some(Effects { soft_edge: soft, raw3d: Some(BEVEL.to_string()), ..Default::default() }),
        ..Default::default()
    };
    let soft = render(vec![line(Some(5.0))]);
    let crisp = render(vec![line(None)]);
    let got = soft(200, 200);
    assert!(got.iter().all(|&c| c < 128), "the line should still draw: {got:?}");
    assert!(near(got, crisp(200, 200), 3), "same as without a soft edge: {got:?} vs {:?}", crisp(200, 200));
}

fn reflection(rotate_with_shape: Option<bool>) -> Effects {
    Effects {
        reflection: Some(Reflection { start_alpha: 0.5, end_alpha: 0.003, end_pos: 0.95, dist: 8.0, rotate_with_shape, ..Default::default() }),
        ..Default::default()
    }
}

#[test]
fn a_rotated_shapes_unrotated_reflection_falls_below_it_on_the_slide() {
    // 100 x 40 pt rectangle turned 90 degrees: its page box is x 130..170, y 70..170.
    let x = Xfrm { rot: 90.0, ..Xfrm::new(100.0, 100.0, 100.0, 40.0) };
    let px = render(vec![rect(x, Rgba::rgb(0, 0, 0), reflection(Some(false)))]);
    let gray = |x, y| px(x, y)[0] as f64;
    assert!(gray(150, 120) < 10.0, "the shape itself: {}", gray(150, 120));
    // Gap of `dist` (8 pt) under the page box.
    assert!(gray(150, 175) > 245.0, "gap below the shape: {}", gray(150, 175));
    // Mirror starts at y = 178 at 50% and fades linearly to 0.3% at 95% of the 100 pt page height:
    // alpha(y) = 0.5 - 0.497 * (y - 178) / 95; black over white -> 255 * (1 - alpha).
    let want = |y: f64| 255.0 * (1.0 - (0.5 - 0.497 * (y - 178.0) / 95.0));
    for y in [182u32, 230] {
        let (g, w) = (gray(150, y), want(f64::from(y) + 0.5));
        assert!((g - w).abs() < 20.0, "reflection at (150,{y}): {g}, want about {w:.0}");
    }
    // Past the fade, nothing.
    assert!(gray(150, 285) > 250.0, "below the reflection: {}", gray(150, 285));
    // Nothing beside the shape (where a reflection built in the shape's own turned frame would land).
    for (sx, sy) in [(100, 120), (110, 90), (200, 120)] {
        assert!(gray(sx, sy) > 250.0, "nothing beside the shape at ({sx},{sy}): {}", gray(sx, sy));
    }
}

#[test]
fn an_unrotated_shapes_reflection_is_the_same_either_way() {
    let x = Xfrm::new(100.0, 100.0, 100.0, 40.0);
    let off = render(vec![rect(x, Rgba::rgb(0, 0, 0), reflection(Some(false)))]);
    let on = render(vec![rect(x, Rgba::rgb(0, 0, 0), reflection(Some(true)))]);
    for (px, py) in [(150, 150), (150, 152), (150, 170), (150, 185), (120, 160)] {
        assert!(near(off(px, py), on(px, py), 2), "({px},{py}): {:?} vs {:?}", off(px, py), on(px, py));
    }
    assert!(off(150, 152)[0] < 200, "the reflection is drawn below the shape: {:?}", off(150, 152));
}
