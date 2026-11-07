//! A date category axis (`c:dateAx`, ECMA-376 §21.2.2.39) with date-serial categories is a time
//! scale: each point sits at its date, so uneven gaps between dates stay proportional. PowerPoint's
//! PDF of a 7-point daily line chart puts every vertex at `left + (serial - min + 0.5) * width / (span
//! + 1)` within 0.1 pt. A text category axis gives every category an equal slot.

use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, DateAxis, TimeUnit};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};

const SCALE: f64 = 2.0;
const TOLERANCE: f64 = 0.02;

/// A one-series line chart, values 2, 10, 2, on the given categories; `date` gives it a daily date axis.
fn deck(categories: &[&str], date: bool) -> Presentation {
    let mut p = Presentation::default();
    {
        let m = Arc::make_mut(&mut p.masters[0]);
        m.theme.colors.colors[4] = Rgba::rgb(0x4F, 0x81, 0xBD);
    }
    let mut c = Chart::sample(ChartType::Line);
    c.series.truncate(1);
    c.series[0].values = vec![Some(2.0), Some(10.0), Some(2.0)];
    c.series[0].marker = Some("none".into());
    c.categories = categories.iter().map(|s| (*s).to_string()).collect();
    c.vary_colors = false;
    c.palette = String::new();
    c.title = None;
    c.legend = None;
    c.gridlines = false;
    if date {
        c.category_format = Some("m/d/yy".into());
        c.cat_date_axis = Some(DateAxis { base_time_unit: Some(TimeUnit::Days), auto: Some(true), ..Default::default() });
    }
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(60.0, 60.0, 840.0, 420.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

/// Where the peak sits between the line's two ends, 0 = first point, 1 = last point. The series is
/// the only blue ink (axes and labels are grey/black); the ends are the outermost blue columns and
/// the peak is the column holding the topmost blue pixel.
fn peak_fraction(p: &Presentation) -> f64 {
    let img = render_slide(p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let (w, h) = (img.width, img.height);
    let blue = |px: [u8; 4]| i32::from(px[2]) - i32::from(px[0]) > 60;
    let (mut left, mut right, mut top) = (u32::MAX, 0u32, (u32::MAX, 0u32));
    for y in 0..h {
        for x in 0..w {
            if blue(img.pixel(x, y)) {
                left = left.min(x);
                right = right.max(x);
                if y < top.0 {
                    top = (y, x);
                }
            }
        }
    }
    assert!(left < right, "no series line drawn");
    // The topmost row of the spike may be a few pixels wide: take its centre.
    let row: Vec<u32> = (0..w).filter(|&x| blue(img.pixel(x, top.0))).collect();
    let peak = f64::from(row[0] + row[row.len() - 1]) / 2.0;
    (peak - f64::from(left)) / f64::from(right - left)
}

fn assert_fraction(p: &Presentation, want: f64, what: &str) {
    let got = peak_fraction(p);
    assert!((got - want).abs() <= TOLERANCE, "{what}: peak at {got:.3} of the way between the ends, want {want:.3}");
}

#[test]
fn dated_points_are_spaced_by_date() {
    // 1/1/69, 1/2/69, 1/11/69: the peak is 1 day into a 10-day span.
    assert_fraction(&deck(&["25204", "25205", "25214"], true), 0.1, "date axis");
}

#[test]
fn uneven_dates_keep_their_proportions() {
    // 8 days into a 10-day span.
    assert_fraction(&deck(&["25204", "25212", "25214"], true), 0.8, "date axis");
}

#[test]
fn a_text_axis_keeps_equal_slots() {
    assert_fraction(&deck(&["25204", "25205", "25214"], false), 0.5, "no date axis");
}

#[test]
fn text_categories_on_a_date_axis_keep_equal_slots() {
    assert_fraction(&deck(&["North", "South", "West"], true), 0.5, "text categories");
}
