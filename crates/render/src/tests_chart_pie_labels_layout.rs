//! Pies and doughnuts WITH data labels, automatic layout (no `c:manualLayout`). PowerPoint draws
//! the circle smaller than the same chart without labels (room for the labels) and draws the
//! labels in the chart's text colour (dark), not white. Expected values were measured from
//! PowerPoint's PDF export of such decks (slide points):
//! - doughnut, style 18, hole 50 %, right legend, title, 18 pt text, percent labels, frame
//!   480 x 320 pt at (120, 110): ring diameter ~226.8, centre (315.4, 287.3);
//! - pie, style 1 (greys), no legend, title, 10 pt text, category + percent labels, frame
//!   648 x 356.4 pt at (36, 126): diameter ~262.8, centre x ~359.6.

use std::sync::Arc;

use deckcraft_model::chart::{ChartType, LabelParts};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};

use crate::Image;
use crate::{RenderOpts, render_slide};

const SCALE: f64 = 2.0;

fn render(c: Chart, frame: Xfrm) -> Image {
    let mut p = Presentation::default();
    let sh = Shape { id: ShapeId(900), xfrm: Some(frame), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn doughnut() -> Image {
    let mut c = Chart::sample(ChartType::Doughnut);
    c.series.truncate(1);
    c.categories = vec!["1st Qtr".into(), "2nd Qtr".into(), "3rd Qtr".into(), "4th Qtr".into()];
    c.series[0].values = vec![Some(8.2), Some(3.2), Some(1.4), Some(1.2)];
    c.series[0].fill = None;
    c.vary_colors = true;
    c.style = 18;
    c.hole_size = 0.5;
    c.title = Some("Sales".into());
    c.legend = Some("r".into());
    c.chart_text_size = Some(18.0);
    c.data_labels = true;
    c.label_parts = Some(LabelParts { series_name: false, category: false, value: false, percent: true, separator: None });
    render(c, Xfrm::new(120.0, 110.0, 480.0, 320.0))
}

fn pie() -> Image {
    let mut c = Chart::sample(ChartType::Pie);
    c.series.truncate(1);
    c.categories = vec!["Approve".into(), "Disapprove".into(), "Neutral".into()];
    c.series[0].values = vec![Some(0.37), Some(0.59), Some(0.04)];
    c.series[0].fill = None;
    c.vary_colors = true;
    c.style = 1;
    c.title = Some("Presidential Approval Rating".into());
    c.legend = None;
    c.chart_text_size = Some(10.0);
    c.data_labels = true;
    c.label_parts = Some(LabelParts { series_name: false, category: true, value: false, percent: true, separator: None });
    render(c, Xfrm::new(36.0, 126.0, 648.0, 356.4))
}

/// Clearly coloured (a slice or a legend key), not grey, black or white.
fn coloured(px: [u8; 4]) -> bool {
    let (r, g, b) = (px[0] as i32, px[1] as i32, px[2] as i32);
    (r - g).abs() + (g - b).abs() > 40
}

fn white(px: [u8; 4]) -> bool {
    px[0] > 230 && px[1] > 230 && px[2] > 230
}

fn dark(px: [u8; 4]) -> bool {
    px[0] < 90 && px[1] < 90 && px[2] < 90
}

/// Bounding box (slide points) of coloured pixels with x in [x0, x1), y in [y0, y1) slide points.
fn bbox(img: &Image, x0: f64, x1: f64, y0: f64, y1: f64) -> (f64, f64, f64, f64) {
    let (mut minx, mut maxx, mut miny, mut maxy) = (u32::MAX, 0, u32::MAX, 0);
    for y in (y0 * SCALE) as u32..(y1 * SCALE) as u32 {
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
fn doughnut_with_labels_is_smaller_like_powerpoint() {
    let img = doughnut();
    let (x0, x1, y0, y1) = bbox(&img, 120.0, 470.0, 110.0, 430.0);
    let d = ((x1 - x0) + (y1 - y0)) / 2.0;
    assert!((d - 226.8).abs() <= 4.0, "ring diameter {d:.1} (PowerPoint ~226.8); x {x0:.1}..{x1:.1} y {y0:.1}..{y1:.1}");
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    assert!((cx - 315.4).abs() <= 4.0, "ring centre x {cx:.1} (PowerPoint ~315.4)");
    assert!((cy - 287.3).abs() <= 4.0, "ring centre y {cy:.1} (PowerPoint ~287.3)");
}

#[test]
fn doughnut_labels_are_dark_text_not_white() {
    // The first slice (8.2 of 14 = 58.6 % of the turn, clockwise from 12 o'clock) has its label
    // centred on the ring's mid radius at the slice's mid angle (105.4 degrees from 12 o'clock).
    let img = doughnut();
    let (x0, x1, y0, y1) = bbox(&img, 120.0, 470.0, 110.0, 430.0);
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let r_out = ((x1 - x0) + (y1 - y0)) / 4.0;
    let r_mid = r_out * 0.75;
    let a = (0.5 * 8.2 / 14.0) * std::f64::consts::TAU;
    let (lx, ly) = (cx + r_mid * a.sin(), cy - r_mid * a.cos());
    let (mut whites, mut darks) = (0, 0);
    for y in ((ly - 7.0) * SCALE) as u32..((ly + 7.0) * SCALE) as u32 {
        for x in ((lx - 12.0) * SCALE) as u32..((lx + 12.0) * SCALE) as u32 {
            let px = img.pixel(x, y);
            whites += white(px) as u32;
            darks += dark(px) as u32;
        }
    }
    assert!(darks >= 20, "dark label pixels around ({lx:.1}, {ly:.1}): {darks} (PowerPoint draws the label in the text colour)");
    assert_eq!(whites, 0, "white label pixels around ({lx:.1}, {ly:.1}) (PowerPoint draws no white label text)");
}

#[test]
fn pie_with_category_percent_labels_is_smaller_like_powerpoint() {
    // Style 1 slices are greys: measure the widest horizontal run of non-white pixels in the
    // plot (the pie's diameter; labels inside the slices are drawn over the slice fill).
    let img = pie();
    let mut best = (0u32, 0u32, 0u32);
    for y in (170.0 * SCALE) as u32..(480.0 * SCALE) as u32 {
        let mut start = None;
        for x in (40.0 * SCALE) as u32..(680.0 * SCALE) as u32 {
            match (white(img.pixel(x, y)), start) {
                (false, None) => start = Some(x),
                (true, Some(s)) => {
                    if x - s > best.0 {
                        best = (x - s, s, y);
                    }
                    start = None;
                }
                _ => {}
            }
        }
    }
    let d = best.0 as f64 / SCALE;
    let cx = (best.1 as f64 / SCALE) + d / 2.0;
    assert!((d - 262.8).abs() <= 5.0, "pie diameter {d:.1} (PowerPoint ~262.8), widest row y {:.1}", best.2 as f64 / SCALE);
    assert!((cx - 359.6).abs() <= 5.0, "pie centre x {cx:.1} (PowerPoint ~359.6)");
}
