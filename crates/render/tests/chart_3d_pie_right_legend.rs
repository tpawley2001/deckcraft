//! A 3-D pie (`c:pie3DChart`, `c:view3D` rotX 30 / rotY 0 / perspective 30) with an automatic
//! right legend (`c:legendPos val="r"`, no `c:manualLayout`) and an automatic title: PowerPoint
//! puts the legend against the frame's right edge (the widest entry's text ends ~10 pt inside it,
//! as on a flat pie) and gives the pie the width that leaves. Expected values were measured from
//! PowerPoint's own PDF export of such a chart (480 x 320 pt frame, 18 pt Calibri text, four
//! categories "1st Qtr".."4th Qtr", title "Sales"): legend keys (the PDF `re` operator) start
//! 398.90 pt from the frame's left; the pie's coloured ink (288 dpi) spans x 15.75..375.50 and
//! y 68.25..279.50 pt in the frame. Before the fix the keys started at 366.3 and the pie spanned
//! x 27.5..345.25, y 85.5..271.75.

use deckcraft_model::chart::{ChartType, Series, View3d};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};
use std::sync::Arc;

const SCALE: f64 = 4.0;
const X0: f64 = 20.0;
const Y0: f64 = 20.0;
const W: f64 = 480.0;
const H: f64 = 320.0;

fn render() -> Image {
    let mut c = Chart::sample(ChartType::Pie);
    c.title = Some("Sales".to_string());
    c.categories = ["1st Qtr", "2nd Qtr", "3rd Qtr", "4th Qtr"].iter().map(|s| s.to_string()).collect();
    c.series = vec![Series { name: "Sales".into(), values: vec![Some(8.2), Some(3.2), Some(1.4), Some(1.2)], ..Default::default() }];
    c.legend = Some("r".to_string());
    c.text_size = Some(18.0);
    c.chart_text_size = Some(18.0);
    c.view3d = Some(View3d { rot_x: 30.0, rot_y: 0.0, perspective: 30.0, right_angle_axes: false, ..Default::default() });
    let mut p = Presentation::default();
    for m in &mut p.masters {
        Arc::make_mut(m).theme.fonts.minor.latin = "Calibri".to_string();
    }
    Arc::make_mut(&mut p.slides[0]).shapes =
        vec![Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(X0, Y0, W, H)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() }];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn coloured(img: &Image, x: u32, y: u32) -> bool {
    let p = img.pixel(x, y);
    let (hi, lo) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
    hi - lo > 40
}

/// Frame-relative bounding box (x0, y0, x1, y1) in points of the coloured ink between the
/// frame-relative columns `from..to`.
fn ink(img: &Image, from: f64, to: f64) -> (f64, f64, f64, f64) {
    let px = |v: f64| ((v * SCALE) as u32).min(img.width - 1);
    let (xa, xb) = (px(X0 + from), px(X0 + to));
    let yb = (((Y0 + H) * SCALE) as u32).min(img.height - 1);
    let mut b = (u32::MAX, u32::MAX, 0, 0);
    for y in px(Y0)..yb {
        for x in xa..xb {
            if coloured(img, x, y) {
                b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
            }
        }
    }
    assert!(b.2 > b.0, "no coloured ink in {from}..{to}");
    let pt = |v: u32, o: f64| f64::from(v) / SCALE - o;
    (pt(b.0, X0), pt(b.1, Y0), pt(b.2 + 1, X0), pt(b.3 + 1, Y0))
}

#[test]
fn legend_keys_sit_where_powerpoint_puts_them() {
    let img = render();
    // Everything coloured right of x = 387 pt is a legend key (PowerPoint's pie ends at 375.5).
    let (kx, ..) = ink(&img, 387.0, W);
    assert!((kx - 398.90).abs() <= 1.5, "legend keys start at {kx:.2} pt, PowerPoint 398.90");
}

#[test]
fn pie_takes_the_width_the_legend_leaves() {
    let img = render();
    let (x0, y0, x1, y1) = ink(&img, 0.0, 387.0);
    assert!((x0 - 15.75).abs() <= 3.0, "pie left {x0:.2}, PowerPoint 15.75");
    assert!((x1 - 375.50).abs() <= 3.0, "pie right {x1:.2}, PowerPoint 375.50");
    assert!((y0 - 68.25).abs() <= 3.0, "pie top {y0:.2}, PowerPoint 68.25");
    assert!((y1 - 279.50).abs() <= 3.0, "pie bottom {y1:.2}, PowerPoint 279.50");
}
