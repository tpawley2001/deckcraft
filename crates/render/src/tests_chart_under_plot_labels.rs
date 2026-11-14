//! Automatic chart layout: the label row under a bar or column chart's plot sits 0.70 em below
//! it, and a horizontal bar chart's plot keeps PowerPoint's top inset and 1.89 em bottom band
//! (measured with 11.97 pt text: plot 3.9 pt below the chart area, 22.6 pt band, labels 9.55 pt
//! under the plot).
use crate::chart::{HIDDEN_LABEL_INSET, plot_rect, under_plot_label_gap};
use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use kurbo::Rect;
use std::sync::Arc;

const AREA: Rect = Rect::new(6.5, 6.5, 640.0, 291.95);
const GUTTERS: (f64, f64) = (60.0, 0.0);

fn near(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() <= 0.3, "{what}: {a} vs {b}");
}

fn bar_plot(base: f64, auto: bool, hidden: (bool, bool)) -> Rect {
    plot_rect(AREA, GUTTERS, base, (true, false, auto), hidden)
}

#[test]
fn bar_plot_insets_follow_the_text_size() {
    let p = bar_plot(11.97, true, (false, false));
    near(p.y0 - AREA.y0, 3.95, "top inset at 11.97 pt");
    near(AREA.y1 - p.y1, 22.62, "bottom band at 11.97 pt");
    let p = bar_plot(18.0, true, (false, false));
    near(p.y0 - AREA.y0, 5.94, "top inset at 18 pt");
    near(AREA.y1 - p.y1, 34.0, "bottom band at 18 pt");
}

#[test]
fn bar_plot_hidden_value_axis_and_manual_layout_unchanged() {
    let p = bar_plot(11.97, true, (false, true));
    near(AREA.y1 - p.y1, HIDDEN_LABEL_INSET * 11.97, "hidden value axis band");
    let p = bar_plot(11.97, false, (false, false));
    near(p.y0, AREA.y0, "manual layout top");
    near(AREA.y1 - p.y1, 1.6 * 11.97, "manual layout band");
    near(p.x0, AREA.x0 + GUTTERS.0, "category gutter untouched");
}

#[test]
fn label_row_gap_under_the_plot() {
    near(under_plot_label_gap(11.97, true, 0.0), 8.38, "auto, lblOffset 100");
    near(under_plot_label_gap(11.97, true, 11.97 * 0.3), 8.38 + 3.59, "auto, lblOffset 200");
    near(under_plot_label_gap(11.97, false, 0.0), 3.0, "manual layout");
    near(under_plot_label_gap(11.97, false, -10.0), 0.0, "never negative");
}

/// End to end: a horizontal bar chart with automatic layout draws its value labels in the band
/// under the plot (dark text pixels start about 9.5 pt under the plot's bottom, not 3 pt).
#[test]
fn bar_value_labels_drawn_below_the_gap() {
    let mut p = Presentation::default();
    let mut c = Chart::sample(ChartType::Bar);
    c.title = None;
    c.legend = None;
    c.gridlines = false;
    c.text_size = Some(11.97);
    c.plot_fill = Some(deckcraft_model::style::Fill::Solid { color: deckcraft_model::ColorRef::rgb(deckcraft_color::Rgba::rgb(255, 0, 0)) });
    c.categories = ["A", "B", "C", "D"].iter().map(|s| s.to_string()).collect();
    c.series.truncate(1);
    c.series[0].values = vec![Some(1.0), Some(2.0), Some(3.0), Some(6.0)];
    Arc::make_mut(&mut p.slides[0]).shapes =
        vec![Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(80.0, 50.0, 600.0, 300.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() }];
    let img = crate::render_slide(&p, 0, &crate::RenderOpts { scale: 1.0, ..Default::default() });
    let mut bottom = 0u32;
    for y in 40..360u32 {
        for x in 300..600u32 {
            let px = img.pixel(x, y);
            if px[0] > 220 && px[1] < 40 && px[2] < 40 {
                bottom = bottom.max(y);
            }
        }
    }
    assert!(bottom > 0, "no red plot found");
    let first_text = (bottom + 1..360).find(|&y| {
        (90..680).any(|x| {
            let px = img.pixel(x, y);
            px[0] < 128 && px[1] < 128 && px[2] < 128
        })
    });
    let Some(first) = first_text else { panic!("no value labels under the plot") };
    let gap = f64::from(first - bottom);
    assert!((7.0..=12.0).contains(&gap), "value labels {gap} px under the plot");
}
