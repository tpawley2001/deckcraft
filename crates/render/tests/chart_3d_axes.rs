//! The 3-D column chart PowerPoint was measured on in `chart_3d_fit.rs`, with the gap width the file
//! gives it (`c:gapWidth` 150): its front columns are as wide as PowerPoint's, and a hidden value
//! axis, or one whose own line has no fill, draws no axis line.

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, Series, View3d};
use deckcraft_model::style::{ColorRef, Fill};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

const FILLS: [Rgba; 3] = [Rgba::rgb(0x4F, 0x81, 0xBD), Rgba::rgb(0xC0, 0x50, 0x4D), Rgba::rgb(0x9B, 0xBB, 0x59)];

fn chart() -> Chart {
    let mut c = Chart::sample(ChartType::Column);
    c.title = None;
    c.legend = Some("r".into());
    c.text_size = Some(18.0);
    (c.gap_width, c.overlap) = (1.5, 0.0);
    c.categories = (1..=4).map(|i| format!("Category {i}")).collect();
    let values = [[4.3, 2.5, 3.5, 4.5], [2.4, 4.4, 1.8, 2.8], [2.0, 2.0, 3.0, 5.0]];
    c.series = values
        .iter()
        .zip(FILLS)
        .enumerate()
        .map(|(i, (v, f))| Series {
            name: format!("Series {}", i + 1),
            values: v.iter().map(|x| Some(*x)).collect(),
            fill: Some(Fill::solid(ColorRef::rgb(f))),
            ..Default::default()
        })
        .collect();
    c.view3d = Some(View3d { perspective: 30.0, series_rows: true, ..Default::default() });
    c
}

fn render(c: Chart) -> Image {
    let sh = Shape { id: ShapeId(7), xfrm: Some(Xfrm::new(36.0, 126.0, 648.0, 356.4)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() })
}

fn blue_runs(img: &Image, y: u32) -> Vec<(u32, u32)> {
    let mut runs: Vec<(u32, u32)> = vec![];
    for x in 0..img.width.min(560) {
        let p = img.pixel(x, y);
        let (r, g, b) = (i32::from(p[0]), i32::from(p[1]), i32::from(p[2]));
        if b > r + 50 && b > g + 25 {
            match runs.last_mut() {
                Some(run) if x <= run.1 + 4 => run.1 = x,
                _ => runs.push((x, x)),
            }
        }
    }
    runs.retain(|r| r.1 - r.0 >= 4);
    runs
}

/// Axis-line grey pixels in the 9 x 9 px square around (x, y).
fn greys_near(img: &Image, x: u32, y: u32) -> usize {
    (y - 4..=y + 4)
        .flat_map(|py| (x - 4..=x + 4).map(move |px| (px, py)))
        .filter(|&(px, py)| {
            let p = img.pixel(px, py);
            let (lo, hi) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
            lo >= 90 && hi <= 185 && hi - lo <= 14
        })
        .count()
}

#[test]
fn front_columns_match_powerpoint_at_its_gap_width() {
    let runs = blue_runs(&render(chart()), 338);
    let expected = [(121.5, 170.2), (206.2, 255.0), (296.2, 344.2), (391.5, 439.5)];
    assert_eq!(runs.len(), 4, "{runs:?}");
    for ((x0, x1), (e0, e1)) in runs.iter().zip(expected) {
        let (x0, x1) = (f64::from(*x0), f64::from(*x1));
        assert!((x0 - e0).abs() <= 6.0 && ((x1 - x0) - (e1 - e0)).abs() <= 5.0, "PowerPoint {e0}..{e1}: {runs:?}");
    }
}

#[test]
fn a_hidden_value_axis_draws_no_line() {
    // Midpoint of PowerPoint's value axis line.
    assert!(greys_near(&render(chart()), 80, 286) > 0, "shown");
    let mut c = chart();
    c.y_hidden = true;
    assert_eq!(greys_near(&render(c), 80, 286), 0, "hidden");
    // `a:noFill` on the axis' own line: the box stays where it was, without the line.
    let mut c = chart();
    c.val_axis_line = Some(deckcraft_model::Line::none());
    assert_eq!(greys_near(&render(c), 80, 286), 0, "no line");
}

#[test]
fn hidden_series_axis_draws_no_depth_labels() {
    let mut c = chart();
    c.legend = None;
    c.series.truncate(2);
    let shown = render(c.clone());
    c.series_axis_hidden = true;
    let hidden = render(c);
    // To the right of the floor, above the category-label row: only depth labels
    // should contribute dark pixels, even when the hidden labels let the plot grow.
    let dark = |img: &Image| {
        (350..420)
            .flat_map(|y| (650..710).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let p = img.pixel(x, y);
                p[0] < 140 && p[1] < 140 && p[2] < 140
            })
            .count()
    };
    assert!(dark(&shown) > 20, "visible series labels must draw text: {}", dark(&shown));
    assert_eq!(dark(&hidden), 0, "hidden series labels");
}
