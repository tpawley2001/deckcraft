//! A bar chart's horizontal value axis takes PowerPoint's automatic major unit: one interval per
//! about 3.1 label heights along the plot's width (the span between the first and last value
//! labels' centres). A clustered bar chart of 1.8, 3.2 and 5.0 with 18 pt value labels whose plot
//! is 273.9 pt wide, as measured on PowerPoint's render, is drawn 0, 2, 4, 6 (not 0, 5, 10).

use std::sync::Arc;

use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};

use crate::place_slide;

fn chart() -> Chart {
    let mut c = Chart::sample(ChartType::Bar);
    c.title = None;
    c.legend = None;
    c.categories = (1..=3).map(|i| format!("Category {i}")).collect();
    c.series.truncate(1);
    if let Some(s) = c.series.first_mut() {
        s.values = vec![Some(1.8), Some(3.2), Some(5.0)];
    }
    c.text_size = Some(18.0);
    c.chart_text_size = Some(18.0);
    c.cat_label_text.size = Some(18.0);
    c.val_label_text.size = Some(18.0);
    c
}

/// The texts placed for the chart, in order.
fn texts(c: &Chart, w: f64, h: f64) -> Vec<String> {
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes =
        vec![Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(36.0, 36.0, w, h)), kind: ShapeKind::Chart(Box::new(c.clone())), ..Default::default() }];
    place_slide(&p, 0).texts.iter().map(|t| t.body.text().trim().to_string()).filter(|s| !s.is_empty()).collect()
}

/// The value axis' labels.
fn value_labels(w: f64, h: f64) -> Vec<String> {
    let chart = chart();
    assert_eq!(chart.kind, ChartType::Bar);
    texts(&chart, w, h).into_iter().filter(|s| s.parse::<f64>().is_ok()).collect()
}

#[test]
fn bar_chart_value_axis_steps_by_two() {
    // The frame's padding (6.5 pt each side) and the category gutter (4.5 label heights) leave a
    // 273.9 pt plot: 4 intervals fit, so 0..6 by 2.
    assert_eq!(value_labels(273.9 + 13.0 + 81.0, 396.0), ["0", "2", "4", "6"]);
}

#[test]
fn wide_bar_chart_value_axis_steps_by_one() {
    // An 8.5 x 5.5 in frame leaves a 514 pt plot: 9 intervals fit, so 0..6 by 1.
    assert_eq!(value_labels(612.0, 396.0), ["0", "1", "2", "3", "4", "5", "6"]);
}
