//! Legend keys of filled series (column/bar): PowerPoint draws a square `0.5493 x` the legend text
//! size and starts the text about `0.25 x` the size after it. Expected values were measured from
//! PowerPoint's own PDF export (key = the PDF `re` operator: 9.8887 pt at 18 pt text, 4.9433 pt at
//! 9 pt; ink gap from the key's right edge to the text ink 5.25 pt and 2.5 pt at 288 dpi).

use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};
use std::sync::Arc;

const SCALE: f64 = 4.0;
const X0: f64 = 20.0;
const Y0: f64 = 20.0;
const W: f64 = 640.0;
const H: f64 = 360.0;

fn deck(text: f64) -> Presentation {
    let mut c = Chart::sample(ChartType::Column);
    c.categories = (1..=4).map(|i| format!("Category {i}")).collect();
    c.series.truncate(3);
    c.title = None;
    c.legend = Some("r".to_string());
    c.text_size = Some(text);
    let mut p = Presentation::default();
    for m in &mut p.masters {
        Arc::make_mut(m).theme.fonts.minor.latin = "Calibri".to_string();
    }
    Arc::make_mut(&mut p.slides[0]).shapes =
        vec![Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(X0, Y0, W, H)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() }];
    p
}

/// (key side, ink gap key -> text) in points of the topmost legend key at the right of the frame.
fn measure(text: f64) -> (f64, f64) {
    let img = render_slide(&deck(text), 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let px = |v: f64| (v * SCALE) as u32;
    let (x0, x1) = (px(X0 + W * 0.5), px(X0 + W).min(img.width - 1));
    let (y0, y1) = (px(Y0), px(Y0 + H).min(img.height - 1));
    let sat = |x: u32, y: u32| {
        let p = img.pixel(x, y);
        let (mx, mn) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
        mx - mn > 60
    };
    // Legend text is grey/black, so the rightmost saturated column in the frame is a key's right
    // edge; the topmost saturated pixel in that column is the first key's top.
    let right = (x0..x1).rev().find(|&x| (y0..y1).any(|y| sat(x, y))).expect("a legend key");
    let top = (y0..y1).find(|&y| sat(right, y)).unwrap();
    let mut left = right;
    while left > x0 && sat(left - 1, top + 2) {
        left -= 1;
    }
    let mut bottom = top;
    while bottom + 1 < y1 && sat(right - 1, bottom + 1) {
        bottom += 1;
    }
    let side = f64::from(right + 1 - left) / SCALE;
    let side_v = f64::from(bottom + 1 - top) / SCALE;
    assert!((side - side_v).abs() <= 0.5, "key is not square: {side} x {side_v}");
    let dark = |x: u32, y: u32| {
        let p = img.pixel(x, y);
        !sat(x, y) && (u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])) / 3 < 128
    };
    let ink = (right + 1..x1).find(|&x| (top..=bottom).any(|y| dark(x, y))).expect("legend text after the key");
    (side, f64::from(ink - right - 1) / SCALE)
}

#[test]
fn key_side_at_18pt() {
    let (side, _) = measure(18.0);
    assert!((side - 9.8887).abs() <= 0.5, "key side {side} pt, PowerPoint 9.89 pt");
}

#[test]
fn key_side_at_9pt() {
    let (side, _) = measure(9.0);
    assert!((side - 4.9433).abs() <= 0.5, "key side {side} pt, PowerPoint 4.94 pt");
}

#[test]
fn key_to_text_gap_at_18pt() {
    let (_, gap) = measure(18.0);
    assert!((gap - 5.25).abs() <= 0.4, "gap {gap} pt, PowerPoint 5.25 pt");
}

#[test]
fn key_to_text_gap_at_9pt() {
    let (_, gap) = measure(9.0);
    assert!((gap - 2.5).abs() <= 0.3, "gap {gap} pt, PowerPoint 2.5 pt");
}
