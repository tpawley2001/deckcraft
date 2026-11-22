//! A chart with no series draws nothing but its chart-area box: PowerPoint exports an empty clustered
//! column chart (axes, gridlines and a legend in the part, but no `c:ser`) as a blank slide.
use crate::{RenderOpts, render_slide};
use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use std::sync::Arc;

/// Non-white pixels inside the chart frame (80, 50, 600 x 400 at scale 1).
fn ink(c: Chart) -> usize {
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes =
        vec![Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(80.0, 50.0, 600.0, 400.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() }];
    let img = render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    let mut n = 0;
    for y in 45..455u32 {
        for x in 75..685u32 {
            let px = img.pixel(x, y);
            if px[0] < 245 || px[1] < 245 || px[2] < 245 {
                n += 1;
            }
        }
    }
    n
}

/// The python-pptx empty chart: clustered columns, value gridlines, a legend, no title, no series.
fn empty(kind: ChartType) -> Chart {
    let mut c = Chart::sample(kind);
    c.title = None;
    c.gridlines = true;
    c.series.clear();
    c
}

#[test]
fn empty_column_chart_is_blank() {
    let n = ink(empty(ChartType::Column));
    assert_eq!(n, 0, "a column chart with no series drew {n} non-white pixels");
}

#[test]
fn empty_line_chart_is_blank() {
    let n = ink(empty(ChartType::Line));
    assert_eq!(n, 0, "a line chart with no series drew {n} non-white pixels");
}

#[test]
fn a_chart_with_one_series_still_draws() {
    let mut c = Chart::sample(ChartType::Column);
    c.series.truncate(1);
    assert!(ink(c) > 500, "a one-series chart must keep its axes and bars");
}

#[test]
fn an_explicit_title_still_draws_on_an_empty_chart() {
    let mut c = empty(ChartType::Column);
    c.title = Some("Quarterly sales".into());
    assert!(ink(c) > 0, "a user's own title on a chart with no series must still be drawn");
}
