//! A horizontal bar chart with PowerPoint's automatic layout fits the gutter left of its plot to
//! the widest category label plus the 0.93 em gap PowerPoint leaves between the labels and the
//! plot (measured on PowerPoint's render: 11.1 pt with 12 pt labels, 16.6 pt with 18 pt ones),
//! rather than a fixed 4.5 em with the labels 0.4 em from the axis.

use std::sync::Arc;

use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use kurbo::Point;

use crate::place_slide;

/// The frame's left edge plus the chart area's padding.
const AREA_X0: f64 = 36.0 + 6.5;
const FRAME_W: f64 = 500.0;

fn chart(kind: ChartType, cats: &[&str], size: f64) -> Chart {
    let mut c = Chart::sample(kind);
    c.title = None;
    c.legend = None;
    c.categories = cats.iter().map(|s| s.to_string()).collect();
    c.series.truncate(1);
    if let Some(s) = c.series.first_mut() {
        s.values = (0..cats.len()).map(|i| Some(1.0 + i as f64)).collect();
    }
    c.text_size = Some(size);
    c.chart_text_size = Some(size);
    c.cat_label_text.size = Some(size);
    c.val_label_text.size = Some(size);
    c
}

fn four(kind: ChartType, size: f64) -> Chart {
    chart(kind, &["Category 1", "Category 2", "Category 3", "Category 4"], size)
}

/// Each placed text with its horizontal extent on the slide.
fn texts(c: &Chart) -> Vec<(String, f64, f64)> {
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes = vec![Shape {
        id: ShapeId(900),
        xfrm: Some(Xfrm::new(36.0, 36.0, FRAME_W, 300.0)),
        kind: ShapeKind::Chart(Box::new(c.clone())),
        ..Default::default()
    }];
    place_slide(&p, 0)
        .texts
        .iter()
        .filter_map(|t| {
            let xs: Vec<f64> = t
                .layout
                .lines
                .iter()
                .flat_map(|l| [l.caret_x.first(), l.caret_x.last()].into_iter().flatten().map(move |x| (t.transform * Point::new(*x, l.baseline)).x))
                .collect();
            let x0 = xs.iter().copied().fold(f64::INFINITY, f64::min);
            let x1 = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let s = t.body.text().trim().to_string();
            (!s.is_empty() && x0.is_finite()).then_some((s, x0, x1))
        })
        .collect()
}

/// The value axis' "0" centre (the plot's left edge), the category labels' right edge and the
/// widest category label's left edge and width.
fn measure(c: &Chart) -> (f64, f64, f64, f64) {
    let all = texts(c);
    let zero = all.iter().find(|t| t.0 == "0").map(|t| (t.1 + t.2) / 2.0).unwrap_or(f64::NAN);
    let cats: Vec<_> = all.iter().filter(|t| c.categories.contains(&t.0)).collect();
    assert_eq!(cats.len(), c.categories.len(), "{all:?}");
    let right = cats.iter().map(|t| t.2).fold(f64::NEG_INFINITY, f64::max);
    let widest = cats.iter().copied().max_by(|a, b| (a.2 - a.1).total_cmp(&(b.2 - b.1)));
    let (left, width) = widest.map_or((f64::NAN, f64::NAN), |t| (t.1, t.2 - t.1));
    (zero, right, left, width)
}

#[test]
fn bar_labels_sit_0_93_em_from_the_plot() {
    let (zero, right, left, width) = measure(&four(ChartType::Bar, 12.0));
    assert!((zero - right - 11.2).abs() <= 1.0, "gap {}", zero - right);
    assert!((zero - left - (width + 11.2)).abs() <= 1.5, "gutter {} for a {width} pt label", zero - left);
    // The widest label starts at the area's edge, not past it.
    assert!(left >= AREA_X0 - 1.5, "label left {left}");
}

#[test]
fn bar_label_gap_scales_with_the_text() {
    let (zero, right, ..) = measure(&four(ChartType::Bar, 18.0));
    assert!((zero - right - 16.7).abs() <= 1.5, "gap {}", zero - right);
}

#[test]
fn short_bar_labels_leave_a_narrow_gutter() {
    let c = chart(ChartType::Bar, &["A", "B", "C"], 12.0);
    let (zero, _, _, width) = measure(&c);
    let gutter = zero - AREA_X0;
    assert!((gutter - (width + 11.2)).abs() <= 1.5, "gutter {gutter} for a {width} pt label");
    assert!(gutter < 30.0, "gutter {gutter}");
}

#[test]
fn label_offset_moves_bar_labels_further_out() {
    let mut c = four(ChartType::Bar, 12.0);
    c.cat_label_offset = Some(200);
    let (zero, right, ..) = measure(&c);
    assert!((zero - right - 14.8).abs() <= 1.0, "gap {}", zero - right);
}

#[test]
fn hidden_bar_labels_keep_the_small_inset() {
    let mut c = four(ChartType::Bar, 12.0);
    c.x_hidden = true;
    let (zero, ..) = {
        let all = texts(&c);
        assert!(!all.iter().any(|t| c.categories.contains(&t.0)), "{all:?}");
        (all.iter().find(|t| t.0 == "0").map(|t| (t.1 + t.2) / 2.0).unwrap_or(f64::NAN), ())
    };
    // HIDDEN_LABEL_INSET of the text size, unchanged.
    assert!(zero - AREA_X0 < 12.0, "plot left {}", zero - AREA_X0);
}

#[test]
fn long_bar_label_gutter_is_capped() {
    let long = "x".repeat(60);
    let c = chart(ChartType::Bar, &[long.as_str(), "B"], 12.0);
    let all = texts(&c);
    let zero = all.iter().find(|t| t.0 == "0").map(|t| (t.1 + t.2) / 2.0).unwrap_or(f64::NAN);
    let area_w = FRAME_W - 13.0;
    assert!(zero - AREA_X0 <= area_w * 0.3 + 0.5, "gutter {}", zero - AREA_X0);
}

#[test]
fn column_chart_layout_is_unchanged() {
    let all = texts(&four(ChartType::Column, 12.0));
    let at = |s: &str| all.iter().find(|t| t.0 == s).map(|t| ((t.1 * 10.0).round() / 10.0, (t.2 * 10.0).round() / 10.0));
    // Recorded before horizontal bar charts' gutter was fitted to their labels.
    assert_eq!(at("0"), Some((52.7, 60.3)));
    assert_eq!(at("Category 1"), Some((97.9, 158.5)));
    assert_eq!(at("Category 4"), Some((437.0, 500.5)));
}
