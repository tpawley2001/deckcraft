//! A column chart whose category axis crosses the value axis inside the plot (here a reversed
//! value axis, `c:orientation val="maxMin"`, crossing at zero) draws its category labels next to
//! that crossing line, inside the plot. PowerPoint then reserves no band for them under the plot:
//! the plot runs down to about the same inset from the chart's bottom as from its top. Expected
//! values were measured from PowerPoint's (Microsoft 365) PDF export of such a chart (slide points;
//! frame 480 x 320 pt at 120, 110; 18 pt chart text; legend at the right; no title).

use std::sync::Arc;

use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};

use crate::Image;
use crate::{RenderOpts, render_slide};

const SCALE: f64 = 2.0;
const FRAME: (f64, f64, f64, f64) = (120.0, 110.0, 480.0, 320.0);

fn column(reversed: bool, values: [[f64; 4]; 3]) -> Image {
    let mut c = Chart::sample(ChartType::Column);
    let proto = c.series[0].clone();
    c.series = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let mut s = proto.clone();
            s.name = format!("Series {}", i + 1);
            s.values = v.iter().map(|x| Some(*x)).collect();
            s.fill = None;
            s
        })
        .collect();
    c.categories = (1..=4).map(|i| format!("Category {i}")).collect();
    c.title = None;
    c.legend = Some("r".into());
    c.text_size = Some(18.0);
    c.gridlines = true;
    c.minor_gridlines = false;
    c.y_reversed = reversed;
    // PowerPoint's automatic scale for these values (-6..6 by 2), pinned so only the plot box is tested.
    c.y_min = Some(-6.0);
    c.y_max = Some(6.0);
    c.y_major = Some(2.0);
    let mut p = Presentation::default();
    let (x, y, w, h) = FRAME;
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(x, y, w, h)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

/// A light neutral grey (gridline) pixel: channels within 12 of each other, lighter than text.
fn grey(px: [u8; 4]) -> bool {
    let (r, g, b) = (i32::from(px[0]), i32::from(px[1]), i32::from(px[2]));
    r.max(g).max(b) - r.min(g).min(b) <= 12 && (150..225).contains(&r)
}

/// The (top, bottom) of the gridline box in slide points: the first and last rows in the frame
/// with at least 120 pt of grey (gridline) pixels.
fn gridline_box(img: &Image) -> (f64, f64) {
    let (fx, fy, fw, fh) = FRAME;
    let (x0, x1) = ((fx * SCALE) as u32, ((fx + fw) * SCALE) as u32);
    let (y0, y1) = ((fy * SCALE) as u32, ((fy + fh) * SCALE) as u32);
    let rows: Vec<u32> = (y0..y1).filter(|&y| (x0..x1).filter(|&x| grey(img.pixel(x, y))).count() as f64 >= 120.0 * SCALE).collect();
    assert!(rows.len() >= 2, "no gridlines found in the frame");
    (f64::from(rows[0]) / SCALE, f64::from(rows[rows.len() - 1] + 1) / SCALE)
}

const MIXED: [[f64; 4]; 3] = [[-4.3, 2.5, 3.5, -4.5], [2.4, -4.4, 1.8, 2.8], [2.0, 2.0, -3.0, 5.0]];

#[test]
fn reversed_axis_crossing_inside_the_plot_reserves_no_label_band() {
    // PowerPoint: top gridline 125.3 pt, bottom gridline 413.3 pt (plot 288 pt tall); the
    // category labels sit on the zero line, inside the plot.
    let (top, bottom) = gridline_box(&column(true, MIXED));
    assert!((top - 125.3).abs() <= 3.0, "plot top {top:.1} (PowerPoint 125.3)");
    assert!((bottom - 413.3).abs() <= 3.0, "plot bottom {bottom:.1} (PowerPoint 413.3)");
}

#[test]
fn labels_under_the_plot_keep_their_band() {
    // Guard: a normal column chart with positive values hangs its labels under the plot, which
    // keeps the band it has today (bottom gridline well above the frame's bottom).
    let positive = [[4.3, 2.5, 3.5, 4.5], [2.4, 4.4, 1.8, 2.8], [2.0, 2.0, 3.0, 5.0]];
    let (_, bottom) = gridline_box(&column(false, positive));
    assert!(bottom <= 400.0, "plot bottom {bottom:.1} must leave the category-label band under it");
}
