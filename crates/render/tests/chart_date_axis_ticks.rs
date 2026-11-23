//! Tick marks on a date category axis (`c:dateAx`, ECMA-376 §21.2.2.39) sit at the major unit, the
//! step the labels use, not at every base unit. PowerPoint's PDF of a 51-day daily line chart with
//! an automatic (7-day) major unit draws 8 ticks: the plot's left edge, then every 7 days. A 5-day
//! chart (major unit 1 day) keeps a tick at every day boundary, right edge included.

use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_model::chart::{AxisTicks, ChartType, DateAxis, TickMark, TimeUnit};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};

const SCALE: f64 = 2.0;

fn deck(categories: &[&str]) -> Presentation {
    let mut p = Presentation::default();
    {
        let m = Arc::make_mut(&mut p.masters[0]);
        m.theme.colors.colors[4] = Rgba::rgb(0x4F, 0x81, 0xBD);
    }
    let mut c = Chart::sample(ChartType::Line);
    c.series.truncate(1);
    c.series[0].values = categories.iter().map(|_| Some(5.0)).collect();
    c.series[0].marker = Some("none".into());
    c.categories = categories.iter().map(|s| (*s).to_string()).collect();
    c.vary_colors = false;
    c.palette = String::new();
    c.title = None;
    c.legend = None;
    c.gridlines = false;
    c.implicit_format = true;
    c.cat_ticks = Some(AxisTicks { major: TickMark::Out, minor: TickMark::None });
    c.category_format = Some("m/d/yy".into());
    c.cat_date_axis = Some(DateAxis { base_time_unit: Some(TimeUnit::Days), auto: Some(true), ..Default::default() });
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(60.0, 60.0, 840.0, 420.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

/// The category axis' tick marks as x pixel centres, plus the plot's x extent (value axis line to
/// the axis line's right end). The axis is the lowest row whose dark, non-blue ink spans most of
/// the chart; the ticks are the dark runs two pixels (1 pt) below it, right of the value axis.
fn ticks(p: &Presentation) -> (Vec<f64>, (u32, u32)) {
    let img = render_slide(p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let (w, h) = (img.width, img.height);
    let dark = |px: [u8; 4]| {
        let (r, g, b) = (i32::from(px[0]), i32::from(px[1]), i32::from(px[2]));
        r < 170 && g < 170 && b < 170 && (b - r).abs() < 40
    };
    let count = |y: u32| (0..w).filter(|&x| dark(img.pixel(x, y))).count();
    let best = (0..h).map(count).max().unwrap_or(0);
    assert!(best > 200, "no category axis line found");
    let axis = (0..h).filter(|&y| count(y) * 10 >= best * 9).max().unwrap();
    let xs: Vec<u32> = (0..w).filter(|&x| dark(img.pixel(x, axis))).collect();
    // The plot's left edge is the value axis line: the column with the most dark ink above the axis.
    let col = |x: u32| (0..axis).filter(|&y| dark(img.pixel(x, y))).count();
    let x0 = (0..w).max_by_key(|&x| col(x)).unwrap();
    let x1 = xs[xs.len() - 1];
    let row = axis + 2;
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for x in x0.saturating_sub(1)..=(x1 + 2).min(w - 1) {
        if dark(img.pixel(x, row)) {
            match runs.last_mut() {
                Some(r) if r.1 + 1 >= x => r.1 = x,
                _ => runs.push((x, x)),
            }
        }
    }
    (runs.iter().map(|&(a, b)| f64::from(a + b) / 2.0).collect(), (x0, x1))
}

#[test]
fn a_51_day_axis_ticks_every_7_days() {
    // 1/1/69 .. 2/20/69 (the dates of a python-pptx sample chart): automatic major unit 7 days.
    let (t, (x0, x1)) = ticks(&deck(&["25204", "25205", "25215", "25223", "25233", "25244", "25254"]));
    assert_eq!(t.len(), 8, "ticks at days 0, 7, ..., 49 only (got {} at {t:?})", t.len());
    let want = f64::from(x0) + f64::from(x1 - x0) * 7.0 / 51.0;
    assert!((t[1] - want).abs() <= 1.5, "second tick at {:.1}, want {want:.1} (7 of 51 days)", t[1]);
}

#[test]
fn a_5_day_axis_keeps_a_tick_per_day() {
    let (t, _) = ticks(&deck(&["25204", "25205", "25206", "25207", "25208"]));
    assert_eq!(t.len(), 6, "every day boundary, both edges (got {t:?})");
}
