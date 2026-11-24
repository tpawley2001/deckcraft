//! Flat pies with a title, a legend at the bottom and no data labels, automatic layout (no
//! `c:manualLayout`). PowerPoint leaves a gap of roughly 17-19 pt between the title and the circle
//! and again between the circle and the legend, so the circle is smaller than the space between
//! them. Expected values were measured from PowerPoint's PDF export of such charts (slide points,
//! Office 2016 default text: title 18.62 pt regular, legend 11.97 pt, other text 13.3 pt).

use std::sync::Arc;

use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};

use crate::Image;
use crate::{RenderOpts, render_slide};

const SCALE: f64 = 2.0;

fn pie(frame: Xfrm, title: f64, legend: f64, text: f64, cats: &[&str], values: &[f64]) -> Image {
    let mut c = Chart::sample(ChartType::Pie);
    c.series.truncate(1);
    c.categories = cats.iter().map(|s| (*s).into()).collect();
    c.series[0].values = values.iter().map(|v| Some(*v)).collect();
    c.series[0].fill = None;
    c.vary_colors = true;
    c.style = 2;
    c.title = Some("Sales".into());
    c.title_size = Some(title);
    c.title_bold = Some(false);
    c.legend = Some("b".into());
    c.legend_text_size = Some(legend);
    c.text_size = Some(text);
    c.data_labels = false;
    c.label_parts = None;
    let mut p = Presentation::default();
    let sh = Shape { id: ShapeId(900), xfrm: Some(frame), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn white(px: [u8; 4]) -> bool {
    px[0] > 230 && px[1] > 230 && px[2] > 230
}

/// The circle's box (slide points): the tallest run of rows inside the frame that hold non-white
/// pixels, between the title band and the legend band, and its widest extent.
fn circle(img: &Image, f: (f64, f64, f64, f64)) -> (f64, f64, f64, f64) {
    let (fx, fy, fw, fh) = f;
    let (x0, x1) = (((fx + 3.0) * SCALE) as u32, ((fx + fw - 3.0) * SCALE) as u32);
    let (y0, y1) = (((fy + 3.0) * SCALE) as u32, ((fy + fh - 3.0) * SCALE) as u32);
    let inked = |y: u32| (x0..x1).any(|x| !white(img.pixel(x, y)));
    let (mut best, mut start) = ((0u32, 0u32), None);
    for y in y0..=y1 {
        match (y < y1 && inked(y), start) {
            (true, None) => start = Some(y),
            (false, Some(s)) => {
                if y - s > best.1 - best.0 {
                    best = (s, y);
                }
                start = None;
            }
            _ => {}
        }
    }
    let (mut minx, mut maxx) = (u32::MAX, 0);
    for y in best.0..best.1 {
        for x in x0..x1 {
            if !white(img.pixel(x, y)) {
                minx = minx.min(x);
                maxx = maxx.max(x);
            }
        }
    }
    assert!(minx <= maxx, "no circle found in the frame");
    (minx as f64 / SCALE, (maxx + 1) as f64 / SCALE, best.0 as f64 / SCALE, best.1 as f64 / SCALE)
}

fn check(f: (f64, f64, f64, f64), title: f64, legend: f64, d_pp: f64, top_pp: f64, cats: &[&str], values: &[f64]) {
    let img = pie(Xfrm::new(f.0, f.1, f.2, f.3), title, legend, 13.3_f64.min(title), cats, values);
    let (x0, x1, y0, y1) = circle(&img, f);
    let d = y1 - y0;
    assert!((d - d_pp).abs() <= 3.0, "circle diameter {d:.1} (PowerPoint {d_pp}); x {x0:.1}..{x1:.1} y {y0:.1}..{y1:.1}");
    assert!((y0 - top_pp).abs() <= 3.0, "circle top {y0:.1} (PowerPoint {top_pp})");
    let cx = (x0 + x1) / 2.0;
    let fcx = f.0 + f.2 / 2.0;
    assert!((cx - fcx).abs() <= 2.0, "circle centre x {cx:.1} (PowerPoint: the frame's centre {fcx:.1})");
}

const QTRS: [&str; 4] = ["1st Qtr", "2nd Qtr", "3rd Qtr", "4th Qtr"];
const SALES: [f64; 4] = [8.2, 3.2, 1.4, 1.2];

#[test]
fn bottom_legend_pie_432x252() {
    check((72.0, 72.0, 432.0, 252.0), 18.62, 11.97, 170.6, 115.2, &QTRS, &SALES);
}

#[test]
fn bottom_legend_pie_353x217() {
    check((76.5, 58.5, 353.4, 216.7), 18.62, 11.97, 134.6, 102.2, &QTRS, &SALES);
}

#[test]
fn bottom_legend_pie_small_182x142() {
    check((33.8, 21.6, 181.7, 142.3), 18.62, 11.97, 62.6, 64.1, &QTRS, &SALES);
}

#[test]
fn bottom_legend_pie_smaller_text_359x210() {
    let months = ["January", "February", "March", "April", "May", "June", "July", "August"];
    check((300.6, 164.8, 358.8, 210.4), 14.0, 9.0, 138.2, 202.3, &months, &[5.0, 8.0, 4.0, 7.0, 4.0, 2.0, 5.0, 6.0]);
}
