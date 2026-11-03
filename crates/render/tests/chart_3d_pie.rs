//! A 3-D pie (`c:pie3DChart`, `c:view3D` rotX 30, perspective 30) renders as a tilted disc with a
//! darker side wall, as PowerPoint draws it. Ratios measured on PowerPoint's PDF of a 3-D pie deck:
//! total height / width 0.586, side wall at the front-centre 0.114 of the width, top face in the
//! slice colour, side wall ~0.55 x as bright. A 2-D pie stays a circle.

use deckcraft_model::chart::{ChartType, Series, View3d};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

const SCALE: f64 = 2.0;

fn chart(view: Option<View3d>) -> Chart {
    let mut c = Chart::sample(ChartType::Pie);
    c.title = None;
    c.legend = None;
    c.categories = vec!["A".into()];
    c.series = vec![Series { name: "S".into(), values: vec![Some(1.0)], ..Default::default() }];
    c.view3d = view;
    c
}

fn view() -> View3d {
    View3d { rot_x: 30.0, rot_y: 0.0, perspective: 30.0, right_angle_axes: false, ..Default::default() }
}

fn render(c: Chart) -> Image {
    let sh = Shape { id: ShapeId(7), xfrm: Some(Xfrm::new(0.0, 0.0, 720.0, 540.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn coloured(p: [u8; 4]) -> bool {
    let (hi, lo) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
    hi - lo > 30
}

/// Bounding box (x0, y0, x1, y1) in pixels of the coloured pixels.
fn bbox(img: &Image) -> (u32, u32, u32, u32) {
    let mut b = (u32::MAX, u32::MAX, 0, 0);
    for y in 0..img.height {
        for x in 0..img.width {
            if coloured(img.pixel(x, y)) {
                b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
            }
        }
    }
    assert!(b.2 > b.0, "no pie drawn");
    b
}

#[test]
fn flat_pie_stays_a_circle() {
    let (x0, y0, x1, y1) = bbox(&render(chart(None)));
    let r = f64::from(y1 - y0) / f64::from(x1 - x0);
    assert!((0.97..=1.03).contains(&r), "2-D pie height/width {r}");
}

#[test]
fn tilted_pie_is_an_ellipse_with_a_side_wall() {
    let img = render(chart(Some(view())));
    let (x0, y0, x1, y1) = bbox(&img);
    let w = f64::from(x1 - x0);
    let r = f64::from(y1 - y0) / w;
    assert!((0.54..=0.64).contains(&r), "3-D pie height/width {r}, PowerPoint 0.586");
    // Down the centre column: the top face in the slice colour, then a darker band (the front wall).
    let cx = (x0 + x1) / 2;
    let face = img.pixel(cx, y0 + (y1 - y0) / 4);
    let bright = |p: [u8; 4]| f64::from(p[0].max(p[1]).max(p[2]));
    let wall = (y0..=y1).filter(|&y| coloured(img.pixel(cx, y)) && bright(img.pixel(cx, y)) < 0.8 * bright(face)).count();
    let d = wall as f64 / w;
    assert!((0.08..=0.15).contains(&d), "front wall {d} of the width, PowerPoint 0.114");
    let lowest = img.pixel(cx, y1 - 2);
    let k = bright(lowest) / bright(face);
    assert!((0.4..=0.75).contains(&k), "front wall {k} x as bright as the face, PowerPoint ~0.55");
}
