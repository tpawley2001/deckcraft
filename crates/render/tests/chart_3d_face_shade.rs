//! 3-D column bars shade their faces like PowerPoint: the top face is the series colour times
//! 0.75 and the side face times 0.635 (both darker than the front). Measured from PowerPoint's
//! PDF of a default 3-D clustered column chart (perspective 30, rotX 15, rotY 20) with the Office
//! 2007 accents: front (78,129,189) -> top (60,98,143), side (50,82,121); front (193,80,76) ->
//! top (145,60,58), side (124,50,48); front (156,188,90) -> top (117,141,68), side (100,119,56).

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, Series, View3d};
use deckcraft_model::style::{ColorRef, Fill};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

fn chart(front: Rgba) -> Chart {
    let mut c = Chart::sample(ChartType::Column);
    c.title = None;
    c.legend = None;
    c.gridlines = false;
    c.y_hidden = true;
    c.categories = vec![String::new()];
    c.y_min = Some(0.0);
    c.y_max = Some(1.0);
    c.series = vec![Series { name: "Series 1".into(), values: vec![Some(1.0)], fill: Some(Fill::solid(ColorRef::rgb(front))), ..Default::default() }];
    c.view3d = Some(View3d::default());
    c
}

fn render(c: Chart) -> Image {
    let sh = Shape { id: ShapeId(7), xfrm: Some(Xfrm::new(0.0, 0.0, 960.0, 540.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() })
}

fn near(p: [u8; 4], c: Rgba) -> bool {
    p[0].abs_diff(c.r) <= 2 && p[1].abs_diff(c.g) <= 2 && p[2].abs_diff(c.b) <= 2
}

/// (top, side) pixels: from the middle of the front face, up past its top edge and right past its
/// right edge, 3 px into the neighbouring face.
fn top_and_side(img: &Image, front: Rgba) -> ([u8; 4], [u8; 4]) {
    let pts: Vec<(u32, u32)> =
        (0..img.height).flat_map(|y| (0..img.width).map(move |x| (x, y))).filter(|&(x, y)| near(img.pixel(x, y), front)).collect();
    assert!(pts.len() > 1000, "the front face is drawn in the series colour: {} px", pts.len());
    let cx = (pts.iter().map(|p| p.0).min().unwrap() + pts.iter().map(|p| p.0).max().unwrap()) / 2;
    let cy = (pts.iter().map(|p| p.1).min().unwrap() + pts.iter().map(|p| p.1).max().unwrap()) / 2;
    let mut y = cy;
    while y > 0 && near(img.pixel(cx, y), front) {
        y -= 1;
    }
    let mut x = cx;
    while x + 1 < img.width && near(img.pixel(x, cy), front) {
        x += 1;
    }
    (img.pixel(cx, y.saturating_sub(3)), img.pixel(x + 3, cy))
}

/// (front, expected top = front x 0.75, expected side = front x 0.635), rounded half away from zero.
const CASES: [(Rgba, Rgba, Rgba); 3] = [
    (Rgba { r: 78, g: 129, b: 189, a: 255 }, Rgba { r: 59, g: 97, b: 142, a: 255 }, Rgba { r: 50, g: 82, b: 120, a: 255 }),
    (Rgba { r: 193, g: 80, b: 76, a: 255 }, Rgba { r: 145, g: 60, b: 57, a: 255 }, Rgba { r: 123, g: 51, b: 48, a: 255 }),
    (Rgba { r: 156, g: 188, b: 90, a: 255 }, Rgba { r: 117, g: 141, b: 68, a: 255 }, Rgba { r: 99, g: 119, b: 57, a: 255 }),
];

#[test]
fn the_top_face_is_the_front_colour_times_three_quarters() {
    for (front, top, _) in CASES {
        let (got, _) = top_and_side(&render(chart(front)), front);
        assert!(near(got, top), "front {front:?}: top face {got:?}, PowerPoint {top:?}");
    }
}

#[test]
fn the_side_face_is_darker_than_the_top() {
    for (front, _, side) in CASES {
        let (_, got) = top_and_side(&render(chart(front)), front);
        assert!(near(got, side), "front {front:?}: side face {got:?}, PowerPoint {side:?}");
    }
}
