//! Automatic chart layout (`c:plotArea/c:layout` empty, ECMA-376 Part 1, 21.2.2.95): the plot area
//! PowerPoint gives a clustered column chart. Expected edges were measured from PowerPoint's own
//! PDF export of two decks with these frames, text sizes, titles and legends (points from the
//! chart frame's top-left; left/right = gridline extent, top = the 6 gridline, bottom = the 0
//! gridline).

use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};
use std::sync::Arc;

const SCALE: f64 = 4.0;
const X0: f64 = 20.0;
const Y0: f64 = 20.0;
const TOL: f64 = 1.5;

struct Case {
    w: f64,
    h: f64,
    text: f64,
    title: Option<f64>,
    legend: &'static str,
    /// left, top, right, bottom
    plot: [f64; 4],
}

/// A: 18 pt text, no title, legend at the right.
const A: Case = Case { w: 648.0, h: 356.4, text: 18.0, title: None, legend: "r", plot: [32.33, 15.99, 548.40, 316.47] };
/// B: 11.97 pt text, an 18.62 pt title, legend at the bottom.
const B: Case = Case { w: 640.0, h: 426.67, text: 11.97, title: Some(18.62), legend: "b", plot: [23.67, 44.03, 629.00, 371.49] };

fn deck(case: &Case) -> Presentation {
    let mut c = Chart::sample(ChartType::Column);
    c.categories = (1..=4).map(|i| format!("Category {i}")).collect();
    c.series.truncate(2);
    c.series[0].values = [4.3, 2.5, 3.5, 4.5].into_iter().map(Some).collect();
    c.series[1].values = [2.4, 4.4, 1.8, 5.0].into_iter().map(Some).collect();
    c.title = case.title.map(|_| "Chart Title".to_string());
    c.title_size = case.title;
    c.legend = Some(case.legend.to_string());
    c.text_size = Some(case.text);
    c.gridlines = true;
    let mut p = Presentation::default();
    // PowerPoint measured these with Calibri body text; Calibri resolves to the metric-compatible
    // bundled Carlito, so label and legend widths match.
    for m in &mut p.masters {
        Arc::make_mut(m).theme.fonts.minor.latin = "Calibri".to_string();
    }
    Arc::make_mut(&mut p.slides[0]).shapes =
        vec![Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(X0, Y0, case.w, case.h)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() }];
    p
}

/// The plot edges found from the gridlines: [left, top, right, bottom] in points from the frame.
fn plot_edges(case: &Case) -> [f64; 4] {
    let img = render_slide(&deck(case), 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let px = |v: f64| (v * SCALE) as u32;
    let (fx0, fx1) = (px(X0), px(X0 + case.w).min(img.width - 1));
    let (fy0, fy1) = (px(Y0), px(Y0 + case.h).min(img.height - 1));
    let grey = |x: u32, y: u32| {
        let p = img.pixel(x, y);
        (120..=235).contains(&p[0]) && p[0].abs_diff(p[1]) <= 3 && p[1].abs_diff(p[2]) <= 3
    };
    let min_run = f64::from(fx1 - fx0) * 0.25;
    let rows: Vec<u32> = (fy0..fy1).filter(|&y| f64::from((fx0..fx1).filter(|&x| grey(x, y)).count() as u32) > min_run).collect();
    assert!(!rows.is_empty(), "no gridlines found");
    // Group rows into bands; each band is one gridline, its centre the line's position.
    let mut bands: Vec<(u32, u32)> = vec![];
    for y in rows {
        match bands.last_mut() {
            Some(b) if y == b.1 + 1 => b.1 = y,
            _ => bands.push((y, y)),
        }
    }
    // Bars may cover the lower gridlines; only the 6 (first) and the 0 (last) line are used.
    assert!(bands.len() >= 2, "gridlines 0..6: {bands:?}");
    let centre = |b: (u32, u32)| (f64::from(b.0) + f64::from(b.1) + 1.0) / 2.0 / SCALE;
    let (top, bottom) = (bands[0], bands[bands.len() - 1]);
    let y = (top.0 + top.1) / 2;
    // The gridline is the longest grey run on its row: the value label centred on the line puts
    // anti-aliased ink on the same row, left of the plot.
    let mut runs: Vec<(u32, u32)> = vec![];
    for x in (fx0..fx1).filter(|&x| grey(x, y)) {
        match runs.last_mut() {
            Some(r) if x == r.1 + 1 => r.1 = x,
            _ => runs.push((x, x)),
        }
    }
    let line = runs.iter().copied().max_by_key(|r| r.1 - r.0).expect("a gridline run");
    let left = f64::from(line.0) / SCALE - X0;
    let right = f64::from(line.1 + 1) / SCALE - X0;
    [left, centre(top) - Y0, right, centre(bottom) - Y0]
}

fn check(name: &str, case: &Case) {
    let got = plot_edges(case);
    let names = ["left", "top", "right", "bottom"];
    let bad: Vec<String> = (0..4)
        .filter(|&i| (got[i] - case.plot[i]).abs() > TOL)
        .map(|i| format!("{}: got {:.2}, PowerPoint {:.2}", names[i], got[i], case.plot[i]))
        .collect();
    assert!(bad.is_empty(), "case {name}: {}", bad.join("; "));
}

#[test]
fn legend_right_no_title_18pt_plot_matches_powerpoint() {
    check("A", &A);
}

#[test]
fn legend_bottom_with_title_12pt_plot_matches_powerpoint() {
    check("B", &B);
}
