//! Automatic chart layout (`c:plotArea/c:layout` and `c:legend/c:layout` empty, ECMA-376 Part 1,
//! 21.2.2.95 / 21.2.2.93): where PowerPoint puts the legend keys of a clustered column chart with
//! the legend at the right. Expected values were measured from PowerPoint's own PDF export of a deck
//! with this frame, text size and data (points from the chart frame's top-left).

use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};
use std::sync::Arc;

const SCALE: f64 = 4.0;
const X0: f64 = 20.0;
const Y0: f64 = 20.0;
const W: f64 = 648.0;
const H: f64 = 356.4;
const TOL: f64 = 0.75;

/// PowerPoint: top of the legend key square of Series 1 and Series 2.
const KEY_TOPS: [f64; 2] = [145.68, 173.04];
/// PowerPoint: left edge of the legend key squares.
const KEY_LEFT: f64 = 566.4;

fn deck() -> Presentation {
    let mut c = Chart::sample(ChartType::Column);
    c.categories = (1..=4).map(|i| format!("Category {i}")).collect();
    c.series[0].values = [4.3, 2.5, 3.5, 4.5].into_iter().map(Some).collect();
    c.series[1].values = [2.4, 4.4, 1.8, 2.8].into_iter().map(Some).collect();
    c.series[2].values = [2.0, 2.0, 3.0, 5.0].into_iter().map(Some).collect();
    c.title = None;
    c.legend = Some("r".to_string());
    c.text_size = Some(18.0);
    c.gridlines = true;
    let mut p = Presentation::default();
    // Measured with Calibri chart text; Calibri resolves to the metric-compatible bundled Carlito.
    for m in &mut p.masters {
        Arc::make_mut(m).theme.fonts.minor.latin = "Calibri".to_string();
    }
    Arc::make_mut(&mut p.slides[0]).shapes =
        vec![Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(X0, Y0, W, H)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() }];
    p
}

/// Legend key squares right of the plot: the vertical bands of saturated (non-grey) pixels in the
/// strip where PowerPoint draws the keys, as (top, left) in points from the frame.
fn key_boxes() -> Vec<(f64, f64)> {
    let img = render_slide(&deck(), 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let px = |v: f64| (v * SCALE) as u32;
    let (x0, x1) = (px(X0 + KEY_LEFT - 12.0), px(X0 + KEY_LEFT + 22.0).min(img.width - 1));
    let (y0, y1) = (px(Y0), px(Y0 + H).min(img.height - 1));
    let coloured = |x: u32, y: u32| {
        let p = img.pixel(x, y);
        let (mx, mn) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
        mx - mn > 60
    };
    let mut boxes = vec![];
    let mut cur: Option<(u32, u32)> = None; // (top row, left column)
    for y in y0..y1 {
        let left = (x0..x1).find(|&x| coloured(x, y));
        match (left, cur) {
            (Some(l), None) => cur = Some((y, l)),
            (Some(l), Some((t, cl))) => cur = Some((t, cl.min(l))),
            (None, Some((t, l))) => {
                boxes.push((f64::from(t) / SCALE - Y0, f64::from(l) / SCALE - X0));
                cur = None;
            }
            (None, None) => {}
        }
    }
    boxes
}

#[test]
fn legend_right_keys_sit_where_powerpoint_draws_them() {
    let boxes = key_boxes();
    assert!(boxes.len() >= 2, "expected 3 legend keys, found {boxes:?}");
    for (i, want) in KEY_TOPS.iter().enumerate() {
        let (top, left) = boxes[i];
        assert!((top - want).abs() <= TOL, "Series {} key top: got {top:.2}, PowerPoint {want:.2}", i + 1);
        assert!((left - KEY_LEFT).abs() <= TOL, "Series {} key left: got {left:.2}, PowerPoint {KEY_LEFT:.2}", i + 1);
    }
}

/// Text size of every label in [`deck`].
const TEXT: f64 = 18.0;
/// PowerPoint: a value tick label's text box (ascent+descent, one size tall) centre below its gridline.
const VALUE_CENTRE_BELOW_GRIDLINE: f64 = 0.61;
/// PowerPoint: a category label's text box top below the axis (the 0 gridline).
const CATEGORY_TOP_BELOW_AXIS: f64 = 15.31;
/// Tolerance for the label checks.
const LABEL_TOL: f64 = 0.5;
/// Carlito's (and Calibri's) typographic ascent and descent, in em: the text box spans 0.75 em above
/// the baseline and 0.25 em below it.
const ASCENT: f64 = 0.75;
const DESCENT: f64 = 0.25;

/// The rendered deck and its gridlines' y centres (top to bottom) in points from the frame.
fn raster() -> (deckcraft_render::Image, Vec<f64>) {
    let img = render_slide(&deck(), 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let px = |v: f64| (v * SCALE) as u32;
    let (fx0, fx1) = (px(X0), px(X0 + W).min(img.width - 1));
    let (fy0, fy1) = (px(Y0), px(Y0 + H).min(img.height - 1));
    let grey = |x: u32, y: u32| {
        let p = img.pixel(x, y);
        (120..=235).contains(&p[0]) && p[0].abs_diff(p[1]) <= 3 && p[1].abs_diff(p[2]) <= 3
    };
    let min_run = f64::from(fx1 - fx0) * 0.25;
    let rows: Vec<u32> = (fy0..fy1).filter(|&y| f64::from((fx0..fx1).filter(|&x| grey(x, y)).count() as u32) > min_run).collect();
    let mut bands: Vec<(u32, u32)> = vec![];
    for y in rows {
        match bands.last_mut() {
            Some(b) if y == b.1 + 1 => b.1 = y,
            _ => bands.push((y, y)),
        }
    }
    let lines = bands.iter().map(|b| (f64::from(b.0) + f64::from(b.1) + 1.0) / 2.0 / SCALE - Y0).collect();
    (img, lines)
}

/// Label ink: a dark neutral pixel.
fn ink(img: &deckcraft_render::Image, x: u32, y: u32) -> bool {
    let p = img.pixel(x, y);
    p[0] < 160 && p[0].abs_diff(p[1]) <= 8 && p[1].abs_diff(p[2]) <= 8
}

/// The lowest row (points from the frame, bottom edge) with ink in columns `x0..x1` (points from
/// the frame) and rows `y0..y1`.
fn ink_bottom(img: &deckcraft_render::Image, (x0, x1): (f64, f64), (y0, y1): (f64, f64)) -> Option<f64> {
    let px = |v: f64| (v * SCALE).round() as u32;
    (px(Y0 + y0)..px(Y0 + y1)).rev().find(|&y| (px(X0 + x0)..px(X0 + x1)).any(|x| ink(img, x, y))).map(|y| f64::from(y + 1) / SCALE - Y0)
}

#[test]
fn value_labels_centre_where_powerpoint_centres_them() {
    let (img, lines) = raster();
    assert_eq!(lines.len(), 7, "gridlines 6..0: {lines:?}");
    // "4" and "2" sit on flat feet: their ink ends on the baseline.
    for (k, label) in [(2usize, "4"), (4, "2")] {
        let g = lines[k];
        let baseline = ink_bottom(&img, (0.0, 30.0), (g - 12.0, g + 12.0)).unwrap_or_else(|| panic!("no ink for label {label}"));
        let centre = baseline - TEXT * ASCENT + TEXT * (ASCENT + DESCENT) / 2.0;
        let below = centre - g;
        assert!(
            (below - VALUE_CENTRE_BELOW_GRIDLINE).abs() <= LABEL_TOL,
            "label {label}: text box centre {below:.2} pt below its gridline, PowerPoint {VALUE_CENTRE_BELOW_GRIDLINE:.2}"
        );
    }
}

#[test]
fn category_labels_sit_where_powerpoint_puts_them() {
    let (img, lines) = raster();
    let axis = *lines.last().expect("the 0 gridline");
    // "Category 1": its ink's right end is the digit "1", whose foot sits on the baseline.
    let px = |v: f64| (v * SCALE).round() as u32;
    let (y0, y1) = (px(Y0 + axis + 2.0), px(Y0 + axis + 40.0));
    let right = (px(X0 + 35.0)..px(X0 + 160.0)).rev().find(|&x| (y0..y1).any(|y| ink(&img, x, y))).expect("category label ink");
    let right = f64::from(right + 1) / SCALE - X0;
    let baseline = ink_bottom(&img, (right - 1.5, right), (axis + 2.0, axis + 40.0)).expect("the digit's foot");
    let top = baseline - TEXT * ASCENT - axis;
    assert!(
        (top - CATEGORY_TOP_BELOW_AXIS).abs() <= LABEL_TOL,
        "category label text box top {top:.2} pt below the axis, PowerPoint {CATEGORY_TOP_BELOW_AXIS:.2}"
    );
}
