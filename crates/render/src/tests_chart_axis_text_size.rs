//! Each axis's labels, and the value axis's automatic major unit, use that axis's own text size:
//! a value axis at 18 pt beside a category axis at 10 pt is scaled for 18 pt labels, as
//! PowerPoint draws it (a 149.3 × 109.0 pt column chart, data up to 5: labels "0" and "10").

use std::sync::Arc;

use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};

use crate::place_slide;

fn chart() -> Chart {
    let mut c = Chart::sample(ChartType::Column);
    c.title = None;
    // The legend below the plot, as on a newly inserted chart.
    c.legend = Some("b".into());
    c.categories = (1..=4).map(|i| format!("Category {i}")).collect();
    c.series.truncate(3);
    let vals = [[4.3, 2.5, 3.5, 4.5], [2.4, 4.4, 1.8, 2.8], [2.0, 2.0, 3.0, 5.0]];
    for (s, v) in c.series.iter_mut().zip(vals) {
        s.values = v.iter().map(|x| Some(*x)).collect();
    }
    // As read from a chart whose chart space says 18 pt and whose category axis says 10 pt.
    c.text_size = Some(10.0);
    c.chart_text_size = Some(18.0);
    c.cat_label_text.size = Some(10.0);
    c.val_label_text.size = Some(18.0);
    c
}

/// Every placed text of the chart: (text, run size).
fn texts(c: &Chart) -> Vec<(String, Option<f64>)> {
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes = vec![Shape {
        id: ShapeId(900),
        xfrm: Some(Xfrm::new(100.0, 100.0, 149.3, 109.0)),
        kind: ShapeKind::Chart(Box::new(c.clone())),
        ..Default::default()
    }];
    place_slide(&p, 0)
        .texts
        .iter()
        .map(|t| (t.body.text().trim().to_string(), t.body.paragraphs.first().and_then(|p| p.runs.first()).and_then(|r| r.props.size)))
        .filter(|(s, _)| !s.is_empty())
        .collect()
}

#[test]
fn value_axis_is_scaled_for_its_own_label_size() {
    let t = texts(&chart());
    let values: Vec<_> = t.iter().filter(|(s, _)| s.parse::<f64>().is_ok()).cloned().collect();
    assert_eq!(values, vec![("0".to_string(), Some(18.0)), ("10".to_string(), Some(18.0))], "all: {t:?}");
    assert!(t.iter().filter(|(s, _)| s.starts_with("Category")).all(|(_, sz)| *sz == Some(10.0)), "{t:?}");
}
