//! A pie chart with an automatic layout (no `c:manualLayout`), a title and a right legend
//! (`c:legendPos val="r"`, ECMA-376 §21.2.2.94), drawn in a 480 x 320 pt frame at (120, 110) with
//! 18 pt chart text, chart style 2 and no series `c:spPr`. Expected values were measured from
//! PowerPoint's PDF export of such a deck (slide points, ±3): the pie spans x 185..446 and
//! y 156..418 (diameter ~261.5, centre x ~315.5), the first legend key's left edge is at x ~519
//! and the slices have no outline (no white line between them).

use std::sync::Arc;

use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};

use crate::Image;
use crate::{RenderOpts, render_slide};

const SCALE: f64 = 2.0;

fn deck() -> Presentation {
    let mut p = Presentation::default();
    let mut c = Chart::sample(ChartType::Pie);
    c.series.truncate(1);
    c.categories = vec!["1st Qtr".into(), "2nd Qtr".into(), "3rd Qtr".into(), "4th Qtr".into()];
    c.series[0].values = vec![Some(8.2), Some(3.2), Some(1.4), Some(1.2)];
    c.series[0].fill = None;
    c.vary_colors = true;
    c.style = 2;
    c.title = Some("Sales".into());
    c.legend = Some("r".into());
    c.chart_text_size = Some(18.0);
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(120.0, 110.0, 480.0, 320.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

fn render() -> Image {
    render_slide(&deck(), 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

/// Clearly coloured (a slice or a legend key), not text grey, black or white.
fn coloured(px: [u8; 4]) -> bool {
    let (r, g, b) = (px[0] as i32, px[1] as i32, px[2] as i32);
    (r - g).abs() + (g - b).abs() > 40
}

fn white(px: [u8; 4]) -> bool {
    px[0] > 230 && px[1] > 230 && px[2] > 230
}

/// Bounding box (slide points) of coloured pixels with x in [x0, x1) slide points.
fn bbox(img: &Image, x0: f64, x1: f64) -> (f64, f64, f64, f64) {
    let (mut minx, mut maxx, mut miny, mut maxy) = (u32::MAX, 0, u32::MAX, 0);
    for y in (110.0 * SCALE) as u32..(430.0 * SCALE) as u32 {
        for x in (x0 * SCALE) as u32..(x1 * SCALE) as u32 {
            if coloured(img.pixel(x, y)) {
                minx = minx.min(x);
                maxx = maxx.max(x);
                miny = miny.min(y);
                maxy = maxy.max(y);
            }
        }
    }
    assert!(minx <= maxx, "nothing coloured in x {x0}..{x1}");
    (minx as f64 / SCALE, maxx as f64 / SCALE, miny as f64 / SCALE, maxy as f64 / SCALE)
}

#[test]
fn pie_fills_the_space_left_of_a_right_legend_like_powerpoint() {
    let img = render();
    let (x0, x1, y0, y1) = bbox(&img, 120.0, 470.0);
    let d = ((x1 - x0) + (y1 - y0)) / 2.0;
    assert!((d - 261.5).abs() <= 3.0, "pie diameter {d:.1} (PowerPoint ~261.5); x {x0:.1}..{x1:.1} y {y0:.1}..{y1:.1}");
    let cx = (x0 + x1) / 2.0;
    assert!((cx - 315.5).abs() <= 3.0, "pie centre x {cx:.1} (PowerPoint ~315.5)");
}

#[test]
fn right_legend_sits_near_the_chart_right_edge_like_powerpoint() {
    let img = render();
    let (kx, _, _, _) = bbox(&img, 470.0, 600.0);
    assert!((kx - 519.0).abs() <= 3.0, "first legend key left {kx:.1} (PowerPoint ~519)");
}

#[test]
fn style_2_slices_have_no_white_borders() {
    // Walk the row 60 pt above the pie's centre across the 12 o'clock edge between the 4th slice
    // (left, purple) and the 1st (right, blue): PowerPoint draws no white line there.
    let img = render();
    let (x0, x1, y0, y1) = bbox(&img, 120.0, 470.0);
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let y = ((cy - 60.0) * SCALE) as u32;
    let whites = ((cx - 10.0) * SCALE) as u32..((cx + 10.0) * SCALE) as u32;
    let n = whites.filter(|&x| white(img.pixel(x, y))).count();
    assert_eq!(n, 0, "white slice border pixels at the 12 o'clock edge (PowerPoint draws none)");
}
