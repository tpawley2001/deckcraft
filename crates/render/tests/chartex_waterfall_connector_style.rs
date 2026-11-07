//! A waterfall's connector lines drawn as PowerPoint (Microsoft 365) draws them, measured from its
//! PDF export of two decks: light grey RGB D9D9D9 (tx1 lumMod 15% lumOff 85% on the Office theme,
//! the default gridline colour), 0.75 pt wide, spanning the gap between two bars at the first
//! bar's end value.
//!
//! The chart is eight points (100, 20, 50, -40, 130 total, -60, 70, 140 total). At value 150
//! only bars 2 (120..170) and 3 (170..130) stand, so a row through 150 meets exactly two bars;
//! the connector from bar 2 to bar 3 is at 170, in the gap between them.

use std::sync::Arc;

use deckcraft_model::chart::{ChartType, Series};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

const SCALE: f64 = 4.0;

fn render() -> Image {
    let values = [100.0, 20.0, 50.0, -40.0, 130.0, -60.0, 70.0, 140.0];
    let c = Chart {
        kind: ChartType::Waterfall,
        series: vec![Series {
            name: "Amount".into(),
            values: values.iter().map(|v| Some(*v)).collect(),
            data_labels: Some(false),
            ..Default::default()
        }],
        subtotals: vec![0, 4, 7],
        gap_width: 0.5,
        waterfall_connectors: true,
        index_categories: true,
        data_labels: false,
        vary_colors: true,
        title: None,
        legend: None,
        gridlines: false,
        ..Default::default()
    };
    let mut p = Presentation::default();
    let sh = Shape { id: ShapeId(700), xfrm: Some(Xfrm::new(60.0, 60.0, 840.0, 440.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

/// A bar pixel: clearly coloured (not grey, not white).
fn saturated(img: &Image, x: u32, y: u32) -> bool {
    let p = img.pixel(x, y);
    let (mx, mn) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
    mx - mn > 40
}

/// Runs of bar pixels at least 20 px long along row `y`.
fn bar_runs(img: &Image, y: u32) -> Vec<(u32, u32)> {
    let mut out = vec![];
    let mut start = None;
    for x in 0..img.width {
        match (saturated(img, x, y), start) {
            (true, None) => start = Some(x),
            (false, Some(s)) => {
                if x - s >= 20 {
                    out.push((s, x));
                }
                start = None;
            }
            _ => {}
        }
    }
    out
}

/// The gap between bars 2 and 3 (columns) and the bars' top row.
fn gap() -> (Image, u32, u32, u32) {
    let img = render();
    let rows: Vec<u32> = (0..img.height).filter(|y| bar_runs(&img, *y).len() == 2).collect();
    assert!(!rows.is_empty(), "a row meets exactly bars 2 and 3");
    let top = rows[0];
    let runs = bar_runs(&img, rows[rows.len() / 2]);
    (img, runs[0].1, runs[1].0, top)
}

#[test]
fn connector_is_powerpoint_light_grey_and_three_quarter_point() {
    let (img, gx0, gx1, top) = gap();
    assert!(gx1 > gx0 + 8, "a gap between the bars: {gx0}..{gx1}");
    let x = (gx0 + gx1) / 2;
    // The non-white pixels of the gap's middle column near the bars' top: the connector.
    let lo = top.saturating_sub(12);
    let ink: Vec<(u32, [u8; 4])> = (lo..top + 12).map(|y| (y, img.pixel(x, y))).filter(|(_, p)| p[..3].iter().any(|c| *c < 250)).collect();
    assert!(!ink.is_empty(), "a connector crosses the gap near y {top}");
    // Its core (darkest pixel) is D9D9D9.
    let core = ink.iter().map(|(_, p)| p[0]).min().expect("ink");
    for (_, p) in &ink {
        let g = p[..3].iter().map(|c| i32::from(*c)).collect::<Vec<_>>();
        assert!((g[0] - g[1]).abs() <= 2 && (g[1] - g[2]).abs() <= 2, "grey, not tinted: {p:?}");
    }
    assert!((i32::from(core) - 217).abs() <= 6, "connector colour {core}, PowerPoint 217 (D9D9D9)");
    // 0.75 pt at scale 4 is 3 px; count fully dark rows (within 12 levels of the core).
    let solid = ink.iter().filter(|(_, p)| i32::from(p[0]) <= i32::from(core) + 12).count() as f64;
    assert!((solid - 0.75 * SCALE).abs() <= 1.0, "connector {solid} px thick, PowerPoint 0.75 pt = {} px", 0.75 * SCALE);
    // It is level with the bars' top (170).
    let ys: Vec<u32> = ink.iter().map(|(y, _)| *y).collect();
    let mid = f64::from(ys[0] + ys[ys.len() - 1]) / 2.0;
    assert!((mid - f64::from(top)).abs() <= 3.0, "connector at row {mid}, bars' top at {top}");
}

#[test]
fn connector_spans_the_gap_only() {
    let (img, gx0, gx1, top) = gap();
    let row = (top.saturating_sub(6)..top + 6).min_by_key(|y| img.pixel((gx0 + gx1) / 2, *y)[0]).expect("row");
    // Inside the gap the line is continuous.
    for x in gx0 + 2..gx1 - 2 {
        assert!(img.pixel(x, row)[0] < 240, "connector continuous at x {x} (gap {gx0}..{gx1})");
    }
}
