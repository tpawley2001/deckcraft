//! A scatter or bubble chart whose value axes cross strictly inside each other's range draws each
//! axis' labels next to its line at the crossing, inside the plot, and PowerPoint then reserves no
//! label band on the plot's left or under it. Expected values were measured from PowerPoint's
//! (Microsoft 365) PDF export of such a chart (slide points; frame 480 x 320 pt at 120, 110; 18 pt
//! chart text; legend at the right; no title; automatic axes x -5..10, y -1..10).

use std::sync::Arc;

use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};

use crate::Image;
use crate::{RenderOpts, render_slide};

const SCALE: f64 = 2.0;
const FRAME: (f64, f64, f64, f64) = (120.0, 110.0, 480.0, 320.0);

const S1: &[(f64, f64, f64)] = &[(0.7, 2.7, 10.0), (1.8, 3.2, 4.0), (2.6, 0.8, 8.0)];
const S2: &[(f64, f64, f64)] = &[(7.0, 7.2, 8.0), (8.1, 2.3, 10.0), (6.2, 8.0, 4.0)];

fn bubble(series: &[&[(f64, f64, f64)]]) -> Image {
    let mut c = Chart::sample(ChartType::Bubble);
    let proto = c.series[0].clone();
    c.series = series
        .iter()
        .enumerate()
        .map(|(i, pts)| {
            let mut s = proto.clone();
            s.name = format!("Series {}", i + 1);
            s.x_values = pts.iter().map(|p| Some(p.0)).collect();
            s.values = pts.iter().map(|p| Some(p.1)).collect();
            s.sizes = pts.iter().map(|p| Some(p.2)).collect();
            s.fill = None;
            s
        })
        .collect();
    c.categories = (0..series.iter().map(|s| s.len()).max().unwrap_or(0)).map(|i| format!("{}", i + 1)).collect();
    c.title = None;
    c.legend = Some("r".into());
    c.text_size = Some(18.0);
    c.gridlines = true;
    c.minor_gridlines = false;
    c.bubble_scale = None;
    c.y_min = None;
    c.y_max = None;
    c.y_major = None;
    let mut p = Presentation::default();
    let (x, y, w, h) = FRAME;
    let sh = Shape { id: ShapeId(901), xfrm: Some(Xfrm::new(x, y, w, h)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

/// A light neutral grey (gridline) pixel: channels within 12 of each other, lighter than text.
fn grey(px: [u8; 4]) -> bool {
    let (r, g, b) = (i32::from(px[0]), i32::from(px[1]), i32::from(px[2]));
    r.max(g).max(b) - r.min(g).min(b) <= 12 && (110..225).contains(&r)
}

/// The gridline box (left, top, bottom) in slide points: top and bottom are the first and last
/// rows in the frame with at least 120 pt of grey pixels; left is where the longest run of grey
/// pixels (gaps up to 3 px bridged, for bubbles drawn over it) in the top gridline row starts.
fn gridline_box(img: &Image) -> (f64, f64, f64) {
    let (fx, fy, fw, fh) = FRAME;
    let (x0, x1) = ((fx * SCALE) as u32, ((fx + fw) * SCALE) as u32);
    let (y0, y1) = ((fy * SCALE) as u32, ((fy + fh) * SCALE) as u32);
    let rows: Vec<u32> = (y0..y1).filter(|&y| (x0..x1).filter(|&x| grey(img.pixel(x, y))).count() as f64 >= 120.0 * SCALE).collect();
    assert!(rows.len() >= 2, "no gridlines found in the frame");
    let top_row = rows[0];
    let (mut best, mut best_len, mut start, mut last) = (x0, 0u32, None::<u32>, x0);
    for x in x0..x1 {
        if grey(img.pixel(x, top_row)) {
            let s = match start {
                Some(s) if x - last <= 4 => s,
                _ => x,
            };
            start = Some(s);
            last = x;
            if x - s + 1 > best_len {
                best_len = x - s + 1;
                best = s;
            }
        }
    }
    (f64::from(best) / SCALE, f64::from(top_row) / SCALE, f64::from(rows[rows.len() - 1] + 1) / SCALE)
}

#[test]
fn xy_inside_crossing_reserves_no_left_or_bottom_band() {
    // PowerPoint: gridline box left 138.5, top 125.5, bottom 414 pt; the y labels sit next to the
    // y axis at x = 0 (256 pt) and the x labels under the y = 0 line, both inside the plot.
    let (left, top, bottom) = gridline_box(&bubble(&[S1, S2]));
    assert!((top - 125.5).abs() <= 3.0, "plot top {top:.1} (PowerPoint 125.5)");
    assert!((bottom - 414.0).abs() <= 3.0, "plot bottom {bottom:.1} (PowerPoint 414.0)");
    assert!((left - 138.5).abs() <= 3.0, "plot left {left:.1} (PowerPoint 138.5)");
}

#[test]
fn xy_inside_crossing_guard_crossing_at_the_minimum_keeps_bands() {
    // Guard: all-positive bubbles (axes 0..4, both crossings at the minimum) keep the label bands
    // they have today: the labels hang left of and under the plot.
    let (left, _, bottom) = gridline_box(&bubble(&[S1]));
    assert!(left >= FRAME.0 + 25.0, "plot left {left:.1} must leave the value-label band");
    assert!(bottom <= 400.0, "plot bottom {bottom:.1} must leave the x-label band under it");
}
