//! Automatic chart layout: the parts of PowerPoint's plot-area placement that don't depend on the
//! font (the outer padding, the half label above the top gridline, the category label band, the
//! gap between the value labels and the plot). The plot is found from its gridlines' longest run,
//! so the value labels on the same rows don't count.

use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};
use std::sync::Arc;

const SCALE: f64 = 4.0;
const X0: f64 = 20.0;
const Y0: f64 = 20.0;

fn render(w: f64, h: f64, text: f64, title: Option<f64>, legend: &str) -> Image {
    let mut c = Chart::sample(ChartType::Column);
    c.categories = (1..=4).map(|i| format!("Category {i}")).collect();
    c.series.truncate(2);
    c.series[0].values = [4.3, 2.5, 3.5, 4.5].into_iter().map(Some).collect();
    c.series[1].values = [2.4, 4.4, 1.8, 5.0].into_iter().map(Some).collect();
    c.title = title.map(|_| "Chart Title".to_string());
    c.title_size = title;
    c.legend = Some(legend.to_string());
    c.text_size = Some(text);
    c.gridlines = true;
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes =
        vec![Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(X0, Y0, w, h)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() }];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn grey(img: &Image, x: u32, y: u32) -> bool {
    let p = img.pixel(x, y);
    (120..=235).contains(&p[0]) && p[0].abs_diff(p[1]) <= 3 && p[1].abs_diff(p[2]) <= 3
}

/// The longest grey run on row `y`: (start, end) in pixels.
fn longest_run(img: &Image, y: u32) -> (u32, u32) {
    let (mut best, mut start) = ((0, 0), None);
    for x in 0..img.width {
        match (grey(img, x, y), start) {
            (true, None) => start = Some(x),
            (false, Some(s)) => {
                if x - s > best.1 - best.0 {
                    best = (s, x);
                }
                start = None;
            }
            _ => {}
        }
    }
    best
}

/// The top and bottom gridlines' rows and the plot's left and right edges (points from the frame),
/// and the right edge of the value label ink left of the plot on the top gridline.
fn measure(img: &Image, w: f64) -> (f64, f64, f64, f64, f64) {
    let rows: Vec<u32> = (0..img.height).filter(|&y| f64::from(longest_run(img, y).1 - longest_run(img, y).0) > w * SCALE * 0.5).collect();
    assert!(rows.len() >= 2, "no gridlines");
    let (first, last) = (rows[0], rows[rows.len() - 1]);
    let band = |y: u32| {
        let mut b = (y, y);
        while rows.contains(&(b.1 + 1)) {
            b.1 += 1;
        }
        while rows.contains(&(b.0.wrapping_sub(1))) {
            b.0 -= 1;
        }
        (f64::from(b.0) + f64::from(b.1) + 1.0) / 2.0 / SCALE
    };
    let (x0, x1) = longest_run(img, first + 1);
    let mid = first + 1;
    let label_right = (0..x0).rev().find(|&x| img.pixel(x, mid)[0] < 200 || img.pixel(x, mid.saturating_sub(4))[0] < 200).unwrap_or(0);
    (f64::from(x0) / SCALE - X0, band(first) - Y0, f64::from(x1) / SCALE - X0, band(last) - Y0, f64::from(label_right + 1) / SCALE - X0)
}

#[test]
fn top_bottom_and_label_gap_follow_the_text_size() {
    // 18 pt text, no title, legend at the right (PowerPoint: top 15.99, bottom 316.47).
    let (left, top, _, bottom, label_right) = measure(&render(648.0, 356.4, 18.0, None, "r"), 648.0);
    assert!((top - 15.99).abs() < 1.0, "top {top}");
    assert!((bottom - 316.47).abs() < 1.0, "bottom {bottom}");
    // PowerPoint leaves 0.93 x the text size between the value labels and the plot.
    assert!((left - label_right - 0.93 * 18.0).abs() < 1.5, "label gap {} (labels end {label_right}, plot {left})", left - label_right);
}

#[test]
fn title_and_bottom_legend_bands_and_right_padding() {
    // 11.97 pt text, an 18.62 pt title, legend at the bottom (PowerPoint: top 44.03, right 629.00,
    // bottom 371.49).
    let (_, top, right, bottom, _) = measure(&render(640.0, 426.67, 11.97, Some(18.62), "b"), 640.0);
    assert!((top - 44.03).abs() < 1.0, "top {top}");
    assert!((right - 629.0).abs() < 1.0, "right {right}");
    assert!((bottom - 371.49).abs() < 1.0, "bottom {bottom}");
}
