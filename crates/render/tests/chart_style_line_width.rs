//! Chart styles 17-24 (row 2 of the ECMA-376 §21.2.2.196 style grid) draw a line series that has no
//! width of its own 3.75 pt wide; other styles keep 2.25 pt and an explicit width always wins.
//! PowerPoint's PDFs of two style-18 decks measure 3.755 pt (288 dpi) and 3.80-3.83 pt (144 dpi)
//! across a flat segment.

use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_model::chart::ChartType;
use deckcraft_model::style::Line;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};

const SCALE: f64 = 2.0;
const TOLERANCE_PX: f64 = 0.75;

fn deck(style: u32, width: Option<f64>) -> Presentation {
    let mut p = Presentation::default();
    {
        let m = Arc::make_mut(&mut p.masters[0]);
        m.theme.colors.colors[4] = Rgba::rgb(0x4F, 0x81, 0xBD);
    }
    let mut c = Chart::sample(ChartType::Line);
    c.series.truncate(1);
    c.series[0].values = vec![Some(2.0), Some(2.0)];
    c.series[0].marker = Some("none".into());
    c.series[0].line = width.map(|w| Line { width: Some(w), ..Default::default() });
    c.categories = vec!["A".into(), "B".into()];
    c.vary_colors = false;
    c.style = style;
    c.palette = String::new();
    c.title = None;
    c.legend = None;
    c.gridlines = false;
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(100.0, 100.0, 600.0, 300.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

/// The anti-aliased thickness, in pixels, of the series line down the chart's middle column: each
/// pixel's coverage is its darkening of the white plot against the line's own (darkest) colour, on
/// the channel where the line differs most from white.
fn thickness(p: &Presentation) -> f64 {
    let img = render_slide(p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let x = (400.0 * SCALE) as u32;
    let (y0, y1) = ((100.0 * SCALE) as u32, (400.0 * SCALE) as u32);
    let col: Vec<[u8; 4]> = (y0..y1).map(|y| img.pixel(x, y)).collect();
    let dark = |px: &[u8; 4]| u32::from(px[0]) + u32::from(px[1]) + u32::from(px[2]);
    let at = (0..col.len()).min_by_key(|&i| dark(&col[i])).unwrap_or(0);
    let core = col[at];
    let ch = (0..3).min_by_key(|&i| core[i]).unwrap_or(0);
    let depth = 255.0 - f64::from(core[ch]);
    assert!(depth > 60.0, "no series line found down the middle column");
    // Only the line itself: the rows within 16 px of its darkest pixel (no axis or plot border).
    col[at.saturating_sub(16)..(at + 17).min(col.len())].iter().map(|px| (255.0 - f64::from(px[ch])) / depth).sum()
}

fn assert_width(p: &Presentation, pt: f64) {
    let got = thickness(p);
    let want = pt * SCALE;
    assert!((got - want).abs() <= TOLERANCE_PX, "line is {got:.2} px thick, want {want:.2} px ({pt} pt)");
}

#[test]
fn style_18_line_is_three_and_three_quarter_points() {
    assert_width(&deck(18, None), 3.75);
}

#[test]
fn every_row_two_style_uses_the_heavy_line() {
    for style in [17, 20, 24] {
        assert_width(&deck(style, None), 3.75);
    }
}

#[test]
fn other_styles_keep_the_default_line() {
    for style in [2, 16, 25] {
        assert_width(&deck(style, None), 2.25);
    }
}

#[test]
fn an_explicit_width_wins_over_the_style() {
    assert_width(&deck(18, Some(1.0)), 1.0);
    assert_width(&deck(2, Some(5.0)), 5.0);
}
