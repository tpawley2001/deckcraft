//! Axis labels remain legible over series without moving their layout or lifting gridlines.
use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_model::chart::{AxisCrossing, ChartType};
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};

use crate::{Image, RenderOpts, render_slide};

fn chart(kind: ChartType) -> Chart {
    let mut c = Chart::sample(kind);
    c.title = None;
    c.legend = None;
    c.categories = (1..=4).map(|i| format!("Category {i}")).collect();
    c.series.truncate(1);
    c.series[0].values = vec![Some(-4.0), Some(3.0), Some(-4.0), Some(3.0)];
    c.series[0].fill = Some(Fill::solid(ColorRef::rgb(Rgba::rgb(0, 0, 255))));
    c.series[0].line = Some(Line { fill: Some(Fill::None), ..Default::default() });
    c.vary_colors = false;
    c.gap_width = 0.0;
    c.text_size = Some(14.0);
    c.text_color = Some(ColorRef::rgb(Rgba::rgb(0, 0, 0)));
    c.gridlines = false;
    c.cat_axis_line = Some(Line { fill: Some(Fill::None), ..Default::default() });
    c.val_axis_line = c.cat_axis_line.clone();
    c
}

fn render(c: &Chart) -> Image {
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes = vec![Shape {
        id: ShapeId(900),
        xfrm: Some(Xfrm::new(100.0, 100.0, 600.0, 300.0)),
        kind: ShapeKind::Chart(Box::new(c.clone())),
        ..Default::default()
    }];
    render_slide(&p, 0, &RenderOpts { scale: 2.0, ..Default::default() })
}

fn dark(px: [u8; 4]) -> bool {
    px[0] < 80 && px[1] < 80 && px[2] < 80
}

fn blue(px: [u8; 4]) -> bool {
    px[0] < 10 && px[1] < 10 && px[2] > 245
}

/// Reference ink and series are rendered separately, so only text strictly inside the series
/// footprint counts. Axis strokes, bar edges and text outside a bar cannot satisfy the test.
fn assert_ink_over_series(c: &Chart, bounds: (u32, u32, u32, u32)) {
    let actual = render(c);
    let mut ink_chart = c.clone();
    ink_chart.series[0].fill = Some(Fill::None);
    ink_chart.series[0].line = Some(Line { fill: Some(Fill::None), ..Default::default() });
    let ink = render(&ink_chart);
    let mut series_chart = c.clone();
    series_chart.text_color = Some(ColorRef::rgb(Rgba::rgba(0, 0, 0, 0)));
    let series = render(&series_chart);
    let (x0, y0, x1, y1) = bounds;
    let mut count = 0;
    for y in y0..y1 {
        for x in x0..x1 {
            if dark(ink.pixel(x, y)) && blue(series.pixel(x, y)) {
                count += 1;
                assert!(dark(actual.pixel(x, y)), "label covered at ({x}, {y})");
            }
        }
    }
    assert!(count >= 20, "only {count} ink pixels overlap the series");
}

#[test]
fn category_labels_at_zero_are_over_columns() {
    let mut c = chart(ChartType::Column);
    // Explicit zero uses the existing labels_moved path; AutoZero keeps labels at the edge.
    c.cat_crosses = AxisCrossing::At(0.0);
    assert_ink_over_series(&c, (320, 300, 1350, 680));
}

#[test]
fn horizontal_value_labels_are_over_bar_outlines() {
    let mut c = chart(ChartType::Bar);
    // The outline of the bottom bar extends beyond the plot into the value-label row (small text
    // keeps that row within the outline's reach, 0.70 em under the plot).
    c.text_size = Some(7.0);
    c.series[0].line = Some(Line::solid(ColorRef::rgb(Rgba::rgb(0, 0, 255)), 20.0));
    assert_ink_over_series(&c, (400, 700, 1350, 800));
}

#[test]
fn gridlines_stay_under_columns() {
    let mut c = chart(ChartType::Column);
    c.gridlines = true;
    c.minor_gridlines = true;
    c.gridline_line = Some(Line::solid(ColorRef::rgb(Rgba::rgb(128, 128, 128)), 1.0));
    c.minor_gridline_line = c.gridline_line.clone();
    let actual = render(&c);
    let mut no_series = c.clone();
    no_series.series[0].fill = Some(Fill::None);
    let grid = render(&no_series);
    c.gridlines = false;
    c.minor_gridlines = false;
    let bars = render(&c);
    let mut count = 0;
    for y in 250..700 {
        for x in 320..1350 {
            let px = grid.pixel(x, y);
            if px[0] == 128 && px[1] == 128 && px[2] == 128 && blue(bars.pixel(x, y)) {
                assert_eq!(actual.pixel(x, y), bars.pixel(x, y));
                count += 1;
            }
        }
    }
    assert!(count >= 100, "no gridline/bar intersections: {count}");
}

#[test]
fn positive_category_label_pixels_and_bounds_stay_unchanged() {
    let mut c = chart(ChartType::Column);
    c.series[0].values = vec![Some(4.0), Some(3.0), Some(4.0), Some(3.0)];
    let actual = render(&c);
    c.series[0].fill = Some(Fill::None);
    let reference = render(&c);
    let mut bounds = (u32::MAX, u32::MAX, 0, 0);
    let mut count = 0;
    for y in 742..800 {
        for x in 320..1350 {
            assert_eq!(actual.pixel(x, y), reference.pixel(x, y), "label row at ({x}, {y})");
            if dark(actual.pixel(x, y)) {
                bounds = (bounds.0.min(x), bounds.1.min(y), bounds.2.max(x), bounds.3.max(y));
                count += 1;
            }
        }
    }
    assert!(count >= 100, "no category ink: {count}");
    // Measured from the synthetic chart with the automatic layout's padding (the labels 0.70 em
    // under the plot; drawn from the ascent+descent text box, as PowerPoint places chart text).
    assert_eq!(bounds, (349, 760, 1313, 785));
}

#[test]
fn box_chart_early_return_keeps_labels_over_boxes() {
    let mut c = chart(ChartType::BoxWhisker);
    c.cat_crosses = AxisCrossing::At(0.0);
    c.categories = (1..=4).flat_map(|i| vec![format!("Category {i}"); 4]).collect();
    c.series[0].values = [-4.0, -3.0, 2.0, 3.0].repeat(4).into_iter().map(Some).collect();
    let actual = render(&c);
    // The same box chart with its boxes unfilled: its labels alone (the box chart pads its frame
    // as PowerPoint does, unlike the column chart of its boxes).
    let mut view = c.clone();
    view.series[0].fill = Some(Fill::None);
    let ink = render(&view);
    for (x0, y0, x1, y1) in [(320, 300, 1350, 680), (208, 220, 248, 730)] {
        let mut count = 0;
        for y in y0..y1 {
            for x in x0..x1 {
                if dark(ink.pixel(x, y)) {
                    assert!(dark(actual.pixel(x, y)), "box chart label covered at ({x}, {y})");
                    count += 1;
                }
            }
        }
        assert!(count >= 20, "missing box chart labels: {count}");
    }
}
