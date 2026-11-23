//! A horizontal value axis with no `c:majorUnit` (ECMA-376 Part 1, 21.2.2.100) takes PowerPoint's
//! automatic unit: one interval per 3.0 tick-label heights along the axis. Measured on PowerPoint's
//! PDF export of 480 x 320 pt charts with 18 pt labels and a right legend: a scatter chart's x axis
//! (x values 0.7, 1.8, 2.6; 317.9 pt between the outer label centres) reads 0, 1, 2, 3, and a
//! horizontal bar chart's value axis (values 4.3, 2.5, 3.5; 273.9 pt) reads 0, 1, 2, 3, 4, 5; one
//! with values 9.0, 6.7, 3.4 (320.9 pt) reads 0, 2, ..., 10. The rule depends on the axis length, so
//! each chart's frame is sized to give the axis PowerPoint's measured length (checked first).

use std::sync::Arc;

use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::place_slide;

const H: f64 = 320.0;

fn chart(kind: ChartType, xs: &[f64], ys: &[f64]) -> Chart {
    let mut c = Chart::sample(kind);
    c.title = None;
    c.legend = Some("r".into());
    c.text_size = Some(18.0);
    c.series.truncate(1);
    c.series[0].name = "Series 1".into();
    c.series[0].values = ys.iter().map(|v| Some(*v)).collect();
    c.series[0].x_values = xs.iter().map(|v| Some(*v)).collect();
    c.categories = (1..=ys.len()).map(|i| format!("Category {i}")).collect();
    c
}

/// The numeric labels of the lowest text row (the horizontal value axis), left to right, and the
/// distance between the first and last label centres.
fn bottom_row(c: Chart, w: f64) -> (Vec<String>, f64) {
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(0.0, 0.0, w, H)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    let mut nums: Vec<(String, f64, f64)> = place_slide(&p, 0)
        .texts
        .iter()
        .filter_map(|t| {
            let s = t.body.text().trim().to_string();
            s.parse::<f64>().ok()?;
            let g = t.layout.runs.iter().find_map(|r| r.glyphs.first())?;
            let at = t.transform * kurbo::Point::new(g.1, g.2);
            Some((s, at.x + t.layout.content_width / 2.0, at.y))
        })
        .collect();
    let low = nums.iter().map(|n| n.2).fold(f64::MIN, f64::max);
    nums.retain(|n| (n.2 - low).abs() < 2.0);
    nums.sort_by(|a, b| a.1.total_cmp(&b.1));
    let span = nums.last().map_or(0.0, |l| l.1) - nums.first().map_or(0.0, |f| f.1);
    (nums.into_iter().map(|n| n.0).collect(), span)
}

const SCATTER_W: f64 = 487.0;
const BAR5_W: f64 = 506.1;
const BAR10_W: f64 = 557.1;

#[test]
fn scatter_x_axis_counts_by_one_like_powerpoint() {
    let (labels, span) = bottom_row(chart(ChartType::Scatter, &[0.7, 1.8, 2.6], &[2.7, 3.2, 0.8]), SCATTER_W);
    assert!((span - 317.9).abs() <= 3.0, "x axis {span:.1} pt long, PowerPoint's 317.9");
    assert_eq!(labels, ["0", "1", "2", "3"], "x axis {span:.1} pt long");
}

#[test]
fn horizontal_bar_value_axis_counts_by_one_like_powerpoint() {
    let (labels, span) = bottom_row(chart(ChartType::Bar, &[], &[4.3, 2.5, 3.5]), BAR5_W);
    assert!((span - 273.9).abs() <= 3.0, "value axis {span:.1} pt long, PowerPoint's 273.9");
    assert_eq!(labels, ["0", "1", "2", "3", "4", "5"], "value axis {span:.1} pt long");
}

#[test]
fn horizontal_bar_value_axis_to_ten_keeps_its_unit_of_two() {
    let (labels, span) = bottom_row(chart(ChartType::Bar, &[], &[9.0, 6.7, 3.4]), BAR10_W);
    assert!((span - 320.9).abs() <= 3.0, "value axis {span:.1} pt long, PowerPoint's 320.9");
    assert_eq!(labels, ["0", "2", "4", "6", "8", "10"], "value axis {span:.1} pt long");
}

#[test]
fn the_horizontal_rule_is_one_interval_per_three_label_heights() {
    use deckcraft_model::chart::value_axis_max_intervals as n;
    // PowerPoint: 273.9 pt / 18 pt labels fits 5 intervals (0..5 by 1); 317.9 pt fits 5, not 6.
    assert_eq!(n(273.9, 18.0, true), 5);
    assert_eq!(n(317.9, 18.0, true), 5);
    assert_eq!(n(320.9, 18.0, true), 5);
    // Kept: a 556 pt axis with 12 pt labels allows the 10 maximum; tiny axes at least 2.
    assert_eq!(n(556.0, 12.0, true), 10);
    assert_eq!(n(60.0, 18.0, true), 2);
    // Vertical axes are unchanged.
    assert_eq!(n(228.8, 18.0, false), 9);
}
