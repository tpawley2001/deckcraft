//! A vertical chart legend (`c:legendPos` l/r/tr, ECMA-376 §21.2.2.95) steps from one entry to the
//! next by PowerPoint's row pitch, not 1.5 x the legend text size. Pitches measured from PowerPoint's
//! PDF export (baseline to baseline of consecutive legend entries):
//!
//! | legend text            | PowerPoint pitch (pt) | 1.5 x size |
//! |------------------------|-----------------------|------------|
//! |  9 pt Calibri Light    | 16.88                 | 13.5       |
//! | 18 pt Calibri          | 27.75 / 27.77         | 27.0       |
//! | 20 pt Lucida Sans bold | 30.17                 | 30.0       |
//!
//! A straight line through them, pitch = 1.20874 x size + 6.00311 pt, fits all three within 0.02 pt
//! (least squares). The test measures the centres of consecutive legend keys, which move with
//! their entries.

use deckcraft_color::Rgba;
use deckcraft_model::chart::ChartType;
use deckcraft_model::style::Fill;
use deckcraft_model::{Chart, ColorRef, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};
use std::sync::Arc;

const SCALE: f64 = 3.0; // px per pt
const FRAME: (f64, f64, f64, f64) = (60.0, 60.0, 600.0, 400.0);
const KEYS: [(u8, u8, u8); 3] = [(0xE0, 0x10, 0x10), (0x10, 0xC0, 0x10), (0x10, 0x10, 0xE0)];

fn deck(size: f64, legend: &str) -> Presentation {
    let mut p = Presentation::default();
    let mut c = Chart::sample(ChartType::Column);
    assert_eq!(c.series.len(), 3, "sample column chart has 3 series");
    for (s, &(r, g, b)) in c.series.iter_mut().zip(&KEYS) {
        s.fill = Some(Fill::solid(ColorRef::rgb(Rgba::rgb(r, g, b))));
    }
    c.vary_colors = false;
    c.title = None;
    c.text_size = Some(size);
    c.legend = Some(legend.into());
    let (x, y, w, h) = FRAME;
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(x, y, w, h)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

fn is(px: [u8; 4], (r, g, b): (u8, u8, u8)) -> bool {
    px[0].abs_diff(r) <= 24 && px[1].abs_diff(g) <= 24 && px[2].abs_diff(b) <= 24
}

/// Centre (x, y) in pt of the legend key of series colour `col`: the right-most (for a side legend)
/// or bottom-most (for a bottom legend) connected run of that colour; bars are left of / above it.
fn key_centre(img: &Image, col: (u8, u8, u8), side: bool) -> (f64, f64) {
    let (fx, fy, fw, fh) = FRAME;
    let (x0, x1) = ((fx * SCALE) as u32, ((fx + fw) * SCALE) as u32);
    let (y0, y1) = ((fy * SCALE) as u32, ((fy + fh) * SCALE) as u32);
    let pts: Vec<(u32, u32)> = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| is(img.pixel(x, y), col)).collect();
    assert!(!pts.is_empty(), "no pixels of {col:?} drawn");
    // The key is small (well under 20 pt); take the pixels within 20 pt of the extreme one.
    let lim = (20.0 * SCALE) as u32;
    let key: Vec<(u32, u32)> = if side {
        let mx = pts.iter().map(|p| p.0).max().unwrap();
        pts.into_iter().filter(|p| p.0 + lim > mx).collect()
    } else {
        let my = pts.iter().map(|p| p.1).max().unwrap();
        pts.into_iter().filter(|p| p.1 + lim > my).collect()
    };
    let n = key.len() as f64;
    let cx = key.iter().map(|p| p.0 as f64 + 0.5).sum::<f64>() / n / SCALE;
    let cy = key.iter().map(|p| p.1 as f64 + 0.5).sum::<f64>() / n / SCALE;
    (cx, cy)
}

/// The two pitches between consecutive keys of a right legend, top to bottom.
fn pitches(size: f64) -> [f64; 2] {
    let img = render_slide(&deck(size, "r"), 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let mut ys: Vec<f64> = KEYS.iter().map(|&k| key_centre(&img, k, true).1).collect();
    ys.sort_by(f64::total_cmp);
    [ys[1] - ys[0], ys[2] - ys[1]]
}

fn powerpoint_pitch(size: f64) -> f64 {
    1.208_74 * size + 6.003_11
}

fn check(size: f64, measured: f64) {
    let want = powerpoint_pitch(size);
    assert!((want - measured).abs() < 0.05, "fit vs PowerPoint at {size} pt: {want} vs {measured}");
    for p in pitches(size) {
        assert!((p - want).abs() < 0.5, "{size} pt legend row pitch {p:.2} pt, PowerPoint {measured} pt");
    }
}

#[test]
fn nine_point_legend_rows_step_like_powerpoint() {
    check(9.0, 16.88);
}

#[test]
fn eighteen_point_legend_rows_step_like_powerpoint() {
    check(18.0, 27.77);
}

#[test]
fn twenty_point_legend_rows_step_like_powerpoint() {
    check(20.0, 30.17);
}

/// Every key of a right legend sits in one column, and the legend stays inside the chart frame.
#[test]
fn right_legend_keys_share_a_column_inside_the_frame() {
    let img = render_slide(&deck(9.0, "r"), 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let cs: Vec<(f64, f64)> = KEYS.iter().map(|&k| key_centre(&img, k, true)).collect();
    let (fx, fy, fw, fh) = FRAME;
    for &(x, y) in &cs {
        assert!((x - cs[0].0).abs() < 0.5, "keys not in one column: {cs:?}");
        assert!(x > fx + fw * 0.6 && x < fx + fw && y > fy && y < fy + fh, "key outside the legend area: {cs:?}");
    }
}

/// A bottom legend is one row: its keys share a y and keep their horizontal layout (no row pitch).
#[test]
fn bottom_legend_stays_one_row() {
    let img = render_slide(&deck(18.0, "b"), 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let cs: Vec<(f64, f64)> = KEYS.iter().map(|&k| key_centre(&img, k, false)).collect();
    for &(_, y) in &cs {
        assert!((y - cs[0].1).abs() < 0.5, "bottom legend keys not on one row: {cs:?}");
    }
}
