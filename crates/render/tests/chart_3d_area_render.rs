//! A 3-D area chart (`c:area3DChart` with a `c:view3D`) is drawn as extruded slabs: the front face
//! in the series colour and the visible top/side faces in a darker shade of it, as PowerPoint draws
//! them (python-pptx's chart-type deck, rotX 15 / rotY 20 / perspective 30). A 2-D area chart has
//! no such shaded faces.

use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, View3d};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};

const SCALE: f64 = 2.0;
const ACCENT1: [u8; 3] = [0x4F, 0x81, 0xBD];

fn deck(view: Option<View3d>) -> Presentation {
    let mut p = Presentation::default();
    {
        let m = Arc::make_mut(&mut p.masters[0]);
        m.theme.colors.colors[4] = Rgba::rgb(ACCENT1[0], ACCENT1[1], ACCENT1[2]);
    }
    let mut c = Chart::sample(ChartType::Area);
    c.series.truncate(1);
    c.series[0].values = vec![Some(3.0), Some(3.0), Some(2.0), Some(1.0), Some(1.0)];
    c.series[0].fill = None;
    c.categories = vec!["A".into(), "B".into(), "C".into(), "D".into(), "E".into()];
    c.vary_colors = false;
    c.style = 2;
    c.palette = String::new();
    c.title = None;
    c.legend = None;
    c.view3d = view;
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(100.0, 100.0, 600.0, 300.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

fn view() -> View3d {
    View3d { rot_x: 15.0, rot_y: 20.0, perspective: 30.0, right_angle_axes: false, series_rows: true, ..Default::default() }
}

/// (front-colour pixels, darker-shade pixels) inside the chart frame. "Darker" = the series' blue
/// hue (never a grey axis or gridline, never blended with the white plot) at least 30 levels darker
/// in total than the series colour.
fn counts(p: &Presentation) -> (usize, usize) {
    let img = render_slide(p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let (mut front, mut dark) = (0, 0);
    let base: i32 = ACCENT1.iter().map(|&v| i32::from(v)).sum();
    for y in (100.0 * SCALE) as u32..(400.0 * SCALE) as u32 {
        for x in (100.0 * SCALE) as u32..(700.0 * SCALE) as u32 {
            let px = img.pixel(x, y);
            let (r, g, b) = (i32::from(px[0]), i32::from(px[1]), i32::from(px[2]));
            if (0..3).all(|i| px[i].abs_diff(ACCENT1[i]) <= 3) {
                front += 1;
            } else if b > r + 40 && b > g + 20 && r + g + b < base - 30 {
                dark += 1;
            }
        }
    }
    (front, dark)
}

#[test]
fn a_3d_area_draws_darker_shaded_faces_of_the_series_colour() {
    let (front, dark) = counts(&deck(Some(view())));
    assert!(front > 2000, "the front face is drawn in the series colour: {front} px");
    assert!(dark > 300, "the extrusion's top/side faces are a darker shade of the series colour: {dark} px");
}

#[test]
fn a_flat_area_has_no_shaded_faces() {
    let (front, dark) = counts(&deck(None));
    assert!(front > 2000, "flat area drawn: {front} px");
    assert!(dark < 50, "a 2-D area has no darker faces: {dark} px");
}

#[test]
fn a_3d_area_differs_from_the_flat_one() {
    let a = render_slide(&deck(Some(view())), 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let b = render_slide(&deck(None), 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let differing = (0..a.height).flat_map(|y| (0..a.width).map(move |x| (x, y))).filter(|&(x, y)| a.pixel(x, y) != b.pixel(x, y)).count();
    assert!(differing > 5000, "the 3-D view changes the drawing: {differing} px differ");
}
