//! Turned legacy perspective 3-D with a viewpoint direction (`legacyPerspectiveBottomLeft`,
//! `legacyPerspectiveBottom`, as the .ppt import writes a shape whose eye sits below / below-left
//! of it): a 4000 pt deep extrusion's sides converge toward a vanishing point outside the box.
//! Expected points measured on PowerPoint's PDF export of two such shapes (126 × 84 pt, yellow):
//! the sides meet about 35 pt down-left of the bottom-left corner (BottomLeft, lat 5°, lon 5°) and
//! about 35 pt below the centre of the bottom edge (Bottom, lon 5°).

use super::{Image, RenderOpts, render_slide};
use deckcraft_color::Rgba;
use deckcraft_model::style::{Fill, Line};
use deckcraft_model::{ColorRef, Effects, Presentation, Shape, ShapeId, Xfrm};

const BOTTOM_LEFT: &str = r#"<a:scene3d><a:camera prst="legacyPerspectiveBottomLeft"><a:rot lat="300000" lon="300000" rev="0"/></a:camera><a:lightRig rig="legacyFlat3" dir="t"/></a:scene3d><a:sp3d extrusionH="50800000"/>"#;
const BOTTOM: &str = r#"<a:scene3d><a:camera prst="legacyPerspectiveBottom"><a:rot lat="0" lon="300000" rev="0"/></a:camera><a:lightRig rig="legacyFlat3" dir="t"/></a:scene3d><a:sp3d extrusionH="50800000"/>"#;

fn render(x: f64, raw3d: &str) -> Image {
    let shape = Shape {
        id: ShapeId(1),
        xfrm: Some(Xfrm::new(x, 342.0, 126.0, 84.0)),
        fill: Some(Fill::solid(ColorRef::rgb(Rgba::rgb(0xFF, 0xFF, 0x00)))),
        line: Some(Line { fill: Some(Fill::None), ..Default::default() }),
        effects: Some(Effects { raw3d: Some(raw3d.to_string()), ..Default::default() }),
        ..Default::default()
    };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![shape];
    render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() })
}

fn is_white(px: [u8; 4]) -> bool {
    px[0] > 245 && px[1] > 245 && px[2] > 245
}

fn check(img: &Image, painted: &[(u32, u32)], blank: &[(u32, u32)]) {
    for &(x, y) in painted {
        assert!(!is_white(img.pixel(x, y)), "({x}, {y}) should be an extrusion side: {:?}", img.pixel(x, y));
    }
    for &(x, y) in blank {
        assert!(is_white(img.pixel(x, y)), "({x}, {y}) should be blank slide: {:?}", img.pixel(x, y));
    }
}

#[test]
fn bottom_left_viewpoint_sides_run_down_left_to_the_vanishing_point() {
    // Box x 246..372, y 342..426; PowerPoint's sides meet near (211, 461).
    let img = render(246.0, BOTTOM_LEFT);
    check(&img, &[(232, 432), (250, 442)], &[(195, 476), (380, 440), (240, 330), (360, 470)]);
}

#[test]
fn bottom_viewpoint_sides_run_straight_down_to_the_vanishing_point() {
    // Box x 204..330, y 342..426; PowerPoint's sides meet near (267, 461).
    let img = render(204.0, BOTTOM);
    check(&img, &[(267, 440), (240, 436), (294, 436)], &[(267, 476), (200, 445), (334, 445), (267, 330)]);
}
