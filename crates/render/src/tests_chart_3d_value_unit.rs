//! A 3-D chart drawn in perspective (`c:view3D` rotX 15, rotY 20, perspective 30, `c:rAngAx val="0"`,
//! ECMA-376 Part 1 §21.2.2.228) picks its automatic value-axis unit from the length the axis has on
//! the page, with labels about 1.6 label sizes apart, like PowerPoint; not from the whole chart height.
//! Expected labels measured on PowerPoint's PDF export of the same charts (18 pt chart text):
//! a 217.26 x 217.98 pt stacked 3-D area chart draws 0, 20, 40, 60 and the 100 % stacked one 0%, 50%,
//! 100%; a 648 x 356.4 pt clustered 3-D column chart over data up to 5 keeps 0..5 by 1.

use std::sync::Arc;

use deckcraft_model::chart::{ChartType, Series, View3d};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};

use crate::place_slide;

/// 2759224 x 2768352 EMU.
const SMALL: (f64, f64) = (217.262_52, 217.981_26);

fn area(kind: ChartType) -> Chart {
    let mut c = Chart::sample(kind);
    c.title = None;
    c.legend = None;
    c.text_size = Some(18.0);
    c.x_hidden = true;
    c.categories = (1..=5).map(|i| i.to_string()).collect();
    let vals = [[32.0, 32.0, 28.0, 12.0, 15.0], [12.0, 12.0, 12.0, 21.0, 28.0]];
    c.series = vals
        .iter()
        .enumerate()
        .map(|(i, v)| Series { name: format!("Series {}", i + 1), values: v.iter().map(|x| Some(*x)).collect(), ..Default::default() })
        .collect();
    c.view3d = Some(View3d::default());
    c
}

fn column(right_angle_axes: bool) -> Chart {
    let mut c = Chart::sample(ChartType::Column);
    c.title = None;
    c.legend = Some("r".into());
    c.text_size = Some(18.0);
    c.categories = (1..=4).map(|i| format!("Category {i}")).collect();
    let vals = [[4.3, 2.5, 3.5, 4.5], [2.4, 4.4, 1.8, 2.8], [2.0, 2.0, 3.0, 5.0]];
    c.series = vals
        .iter()
        .enumerate()
        .map(|(i, v)| Series { name: format!("Series {}", i + 1), values: v.iter().map(|x| Some(*x)).collect(), ..Default::default() })
        .collect();
    c.view3d = Some(View3d { series_rows: true, right_angle_axes, ..Default::default() });
    c
}

/// The value-axis labels (texts that are a number, or a number and '%'), bottom to top.
fn value_labels(c: Chart, (w, h): (f64, f64)) -> Vec<String> {
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(0.0, 0.0, w, h)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    let mut all: Vec<(String, f64)> = place_slide(&p, 0)
        .texts
        .iter()
        .filter_map(|t| {
            let s = t.body.text().trim().to_string();
            let num = s.strip_suffix('%').unwrap_or(&s);
            if num.is_empty() || num.parse::<f64>().is_err() {
                return None;
            }
            let g = t.layout.runs.iter().find_map(|r| r.glyphs.first())?;
            let at = t.transform * kurbo::Point::new(g.1, g.2);
            Some((s, at.y))
        })
        .collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    all.into_iter().map(|t| t.0).collect()
}

#[test]
fn small_stacked_3d_area_uses_powerpoints_unit() {
    assert_eq!(value_labels(area(ChartType::StackedArea), SMALL), ["0", "20", "40", "60"]);
}

#[test]
fn small_percent_3d_area_uses_powerpoints_unit() {
    assert_eq!(value_labels(area(ChartType::PercentArea), SMALL), ["0%", "50%", "100%"]);
}

#[test]
fn large_perspective_column_keeps_unit_one() {
    assert_eq!(value_labels(column(false), (648.0, 356.375_039)), ["0", "1", "2", "3", "4", "5"]);
}
