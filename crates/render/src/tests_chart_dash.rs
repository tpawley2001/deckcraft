//! Dashed and dotted chart lines (`a:prstDash` / `a:custDash` on a chart part's `c:spPr/a:ln`)
//! draw with the same pattern as a shape's line: lengths are multiples of the line width, round
//! caps sitting inside each dash. Covers series lines, gridlines, bar borders, legend key lines
//! and the marker symbols and sizes.

use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, Series};
use deckcraft_model::style::{ColorRef, Dash, Fill, Line};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};

use crate::{Image, RenderOpts, render_slide};

const SCALE: f64 = 2.0;
const WIDTH: f64 = 3.0;
/// The chart's frame: (0, 0) to (CHART_W, 360) pt on the slide.
const CHART_W: f64 = 480.0;
/// The device column through the middle of the chart.
const MID_X: u32 = (CHART_W / 2.0 * SCALE) as u32;
const COLS: [Rgba; 3] = [Rgba::rgb(0xC0, 0x20, 0x20), Rgba::rgb(0x20, 0x40, 0xC0), Rgba::rgb(0x10, 0x90, 0x30)];

fn render(c: Chart) -> Image {
    let sh = Shape { id: ShapeId(7), xfrm: Some(Xfrm::new(0.0, 0.0, CHART_W, 360.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

/// How far pixel `(x, y)` is painted in `c` over the white slide: 0 white, 1 fully `c`.
fn coverage(img: &Image, x: u32, y: u32, c: Rgba) -> f64 {
    let p = img.pixel(x, y);
    let (i, depth) = [255 - c.r, 255 - c.g, 255 - c.b].into_iter().enumerate().max_by_key(|(_, d)| *d).unwrap_or((0, 1));
    let off = [p[0], p[1], p[2]];
    let close = off.iter().zip([c.r, c.g, c.b]).all(|(a, b)| a.abs_diff(b) <= 90 || *a > 200);
    if !close {
        return 0.0;
    }
    f64::from(255 - off[i]) / f64::from(depth.max(1))
}

fn painted(img: &Image, x: u32, y: u32, c: Rgba) -> bool {
    coverage(img, x, y, c) > 0.5
}

/// Run lengths (in pixels) of painted and unpainted pixels along row `y` from the first painted
/// pixel to the last: `(runs, gaps)`, in order.
fn runs_on_row(img: &Image, y: u32, c: Rgba) -> (Vec<u32>, Vec<u32>) {
    let row: Vec<bool> = (0..(CHART_W * SCALE) as u32).map(|x| painted(img, x, y, c)).collect();
    let (Some(first), Some(last)) = (row.iter().position(|v| *v), row.iter().rposition(|v| *v)) else { return (vec![], vec![]) };
    let (mut runs, mut gaps) = (vec![], vec![]);
    let mut i = first;
    while i <= last {
        let on = row[i];
        let start = i;
        while i <= last && row[i] == on {
            i += 1;
        }
        let len = (i - start) as u32;
        if on { runs.push(len) } else { gaps.push(len) }
    }
    (runs, gaps)
}

/// The row through the middle of colour `c`'s horizontal line in the plot's middle column.
fn line_row(img: &Image, c: Rgba) -> u32 {
    let x = MID_X;
    let rows: Vec<u32> = (0..img.height).filter(|&y| painted(img, x, y, c)).collect();
    // A dashed line may have a gap in the middle column: try the columns either side.
    let rows = if rows.is_empty() {
        (0..MID_X / 4)
            .map(|dx| (0..img.height).filter(|&y| painted(img, x + dx, y, c)).collect::<Vec<u32>>())
            .find(|r| !r.is_empty())
            .unwrap_or_default()
    } else {
        rows
    };
    assert!(!rows.is_empty(), "no line in {c:?}");
    (rows[0] + rows[rows.len() - 1]) / 2
}

/// A line chart of three flat series (values 1, 2, 3 at every category) in `COLS`, 3 pt wide,
/// with no title, legend, axes or gridlines.
fn line_chart(dashes: [Option<Dash>; 3]) -> Chart {
    let mut c = Chart::sample(ChartType::Line);
    c.title = None;
    c.legend = None;
    c.gridlines = false;
    c.y_hidden = true;
    c.x_hidden = true;
    c.categories = vec!["A".into(), "B".into(), "C".into()];
    c.y_min = Some(0.0);
    c.y_max = Some(4.0);
    c.series = dashes
        .into_iter()
        .enumerate()
        .map(|(i, dash)| Series {
            name: format!("Series {}", i + 1),
            values: vec![Some(i as f64 + 1.0); 3],
            line: Some(Line { dash, ..Line::solid(ColorRef::rgb(COLS[i]), WIDTH) }),
            fill: Some(Fill::solid(ColorRef::rgb(COLS[i]))),
            ..Default::default()
        })
        .collect();
    c
}

fn preset(name: &str) -> Dash {
    Dash::Preset { name: name.into() }
}

/// The pattern's (dash, gap) in device pixels for a `WIDTH` line.
fn expected(d: &Dash) -> (f64, f64) {
    let p = d.pattern();
    (p[0] * WIDTH * SCALE, p[1] * WIDTH * SCALE)
}

fn assert_near(got: u32, want: f64, what: &str) {
    assert!((f64::from(got) - want).abs() <= 1.5, "{what}: {got} px, expected {want} px");
}

#[test]
fn a_solid_series_line_stays_unbroken() {
    let img = render(line_chart([None, Some(preset("dash")), Some(preset("sysDot"))]));
    let y = line_row(&img, COLS[0]);
    let (runs, gaps) = runs_on_row(&img, y, COLS[0]);
    assert_eq!(runs.len(), 1, "one solid run, gaps {gaps:?}");
    assert!(f64::from(runs[0]) > f64::from(MID_X));
}

#[test]
fn a_dashed_series_line_alternates_dashes_and_gaps_of_its_pattern() {
    let d = preset("dash");
    let img = render(line_chart([None, Some(d.clone()), None]));
    let y = line_row(&img, COLS[1]);
    let (runs, gaps) = runs_on_row(&img, y, COLS[1]);
    assert!(runs.len() > 5 && gaps.len() > 5, "runs {runs:?} gaps {gaps:?}");
    let (dash, gap) = expected(&d);
    assert_near(runs[0], dash, "first dash");
    assert_near(gaps[0], gap, "first gap");
    assert_near(runs[1], dash, "second dash");
}

#[test]
fn a_system_dotted_series_line_draws_dots_one_width_apart() {
    let d = preset("sysDot");
    let img = render(line_chart([None, None, Some(d.clone())]));
    let y = line_row(&img, COLS[2]);
    let (runs, gaps) = runs_on_row(&img, y, COLS[2]);
    assert!(runs.len() > 10, "runs {runs:?}");
    let (dot, gap) = expected(&d);
    for (i, (r, g)) in runs.iter().zip(&gaps).take(5).enumerate() {
        assert_near(*r, dot, &format!("dot {i}"));
        assert_near(*g, gap, &format!("gap {i}"));
    }
}

#[test]
fn a_custom_dash_scales_with_the_line_width() {
    let d = Dash::Custom { pattern: vec![(2.0, 1.0)] };
    let img = render(line_chart([None, Some(d.clone()), None]));
    let y = line_row(&img, COLS[1]);
    let (runs, gaps) = runs_on_row(&img, y, COLS[1]);
    let (dash, gap) = expected(&d);
    assert_near(runs[0], dash, "first dash");
    assert_near(gaps[0], gap, "first gap");
}

#[test]
fn a_dashed_line_series_has_a_dashed_legend_key() {
    // The longest run of series 2's colour on any row of the legend, right of the plot.
    let key_run = |dash: Option<Dash>| {
        let mut c = line_chart([None, dash, None]);
        c.legend = Some("r".into());
        let img = render(c);
        let x0 = MID_X * 3 / 2;
        (0..img.height)
            .map(|y| {
                let (mut best, mut cur) = (0u32, 0u32);
                for x in x0..MID_X * 2 {
                    cur = if painted(&img, x, y, COLS[1]) { cur + 1 } else { 0 };
                    best = best.max(cur);
                }
                best
            })
            .max()
            .unwrap_or(0)
    };
    let solid = key_run(None);
    let dashed = key_run(Some(preset("dash")));
    assert!(dashed > 0, "no dashed key");
    // A 3 pt "dash" key shows its first 4-width dash, then a gap where the solid key goes on.
    let (dash, _) = expected(&preset("dash"));
    assert_near(dashed, dash, "legend key dash");
    assert!(solid > dashed, "solid key {solid} px, dashed {dashed} px");
}

const GRID: Rgba = Rgba::rgb(0xE0, 0x10, 0x10);

/// Unpainted pixels along a major gridline, between its painted ends.
fn gridline_gaps(dash: Option<Dash>) -> u32 {
    let mut c = line_chart([None, None, None]);
    for s in &mut c.series {
        s.line = Some(Line::none());
    }
    c.gridlines = true;
    c.gridline_line = Some(Line { dash, ..Line::solid(ColorRef::rgb(GRID), 1.0) });
    let img = render(c);
    let y = line_row(&img, GRID);
    runs_on_row(&img, y, GRID).1.iter().sum()
}

#[test]
fn dashed_gridlines_have_gaps_and_solid_ones_none() {
    assert_eq!(gridline_gaps(None), 0);
    assert!(gridline_gaps(Some(preset("lgDash"))) > 0);
}

/// Unpainted pixels along the top border of a column, between its painted ends.
fn bar_border_gaps(dash: Option<Dash>) -> u32 {
    let mut c = Chart::sample(ChartType::Column);
    c.title = None;
    c.legend = None;
    c.gridlines = false;
    c.y_hidden = true;
    c.x_hidden = true;
    c.categories = vec!["A".into()];
    c.y_min = Some(0.0);
    c.y_max = Some(2.0);
    c.series = vec![Series {
        name: "S".into(),
        values: vec![Some(1.0)],
        fill: Some(Fill::solid(ColorRef::rgb(COLS[1]))),
        line: Some(Line { dash, ..Line::solid(ColorRef::rgb(GRID), 2.0) }),
        ..Default::default()
    }];
    let img = render(c);
    // The border's topmost painted row.
    let x = MID_X;
    let top = (0..img.height).find(|&y| painted(&img, x, y, GRID) || (1..40).any(|dx| painted(&img, x + dx, y, GRID)));
    let Some(top) = top else { panic!("no bar border") };
    let y = top + (SCALE as u32) / 2;
    runs_on_row(&img, y, GRID).1.iter().sum()
}

#[test]
fn a_dashed_bar_border_has_gaps() {
    assert_eq!(bar_border_gaps(None), 0);
    assert!(bar_border_gaps(Some(preset("dash"))) > 0);
}

/// Painted rows of colour `c`: each row's (y, first x, last x).
fn rows_of(img: &Image, c: Rgba) -> Vec<(u32, u32, u32)> {
    (0..img.height)
        .filter_map(|y| {
            let xs: Vec<u32> = (0..img.width).filter(|&x| painted(img, x, y, c)).collect();
            Some((y, *xs.first()?, *xs.last()?))
        })
        .collect()
}

#[test]
fn markers_draw_their_symbol_at_their_size() {
    let mut c = line_chart([None, None, None]);
    c.kind = ChartType::LineMarkers;
    c.categories = vec!["A".into()];
    c.series.truncate(2);
    for (s, symbol) in c.series.iter_mut().zip(["square", "triangle"]) {
        s.values = vec![s.values[0]];
        s.line = Some(Line::none());
        s.marker = Some(symbol.into());
        s.marker_size = Some(9.0);
        s.marker_line = Some(Line::none());
    }
    let img = render(c);
    let want = 9.0 * SCALE;
    for col in [COLS[0], COLS[1]] {
        let rows = rows_of(&img, col);
        assert!(!rows.is_empty(), "no marker in {col:?}");
        let x0 = rows.iter().map(|r| r.1).min().unwrap_or(0);
        let x1 = rows.iter().map(|r| r.2).max().unwrap_or(0);
        assert!((f64::from(x1 - x0 + 1) - want).abs() <= 2.0, "{col:?} marker {} px wide, expected {want}", x1 - x0 + 1);
    }
    let tri = rows_of(&img, COLS[1]);
    let (top, bottom) = (tri[0], tri[tri.len() - 1]);
    assert!(top.2 - top.1 < bottom.2 - bottom.1, "triangle top {top:?} bottom {bottom:?}");
}
