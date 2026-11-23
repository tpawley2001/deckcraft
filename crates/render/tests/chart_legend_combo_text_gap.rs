//! Space between the key and the text in a legend that mixes bar and line series. Measured on
//! PowerPoint's PDF export (18 pt Calibri, right legend, 3 bars + 2 lines): every row's text starts
//! at the same x, ~0.96 pt of ink after the line key's round-capped ink and ~2.6 pt after the
//! (narrower) bar key, so the legend is no wider than the shared key slot plus the text.

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, Series};
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

const SCALE: f64 = 4.0;
const CHART_W: f64 = 480.0;
const BLUE: Rgba = Rgba { r: 0x30, g: 0x50, b: 0xC0, a: 255 };
const RED: Rgba = Rgba { r: 0xC0, g: 0x30, b: 0x30, a: 255 };

fn chart(with_line: bool) -> Chart {
    let mut c = Chart::sample(if with_line { ChartType::Combo } else { ChartType::Column });
    c.title = None;
    c.gridlines = false;
    c.legend = Some("r".into());
    c.text_size = Some(18.0);
    c.categories = vec!["A".into(), "B".into()];
    c.y_min = Some(0.0);
    c.y_max = Some(1.0);
    let mut series = vec![Series {
        name: "Bars".into(),
        kind: with_line.then_some(ChartType::Column),
        values: vec![None, None],
        fill: Some(Fill::solid(ColorRef::rgb(BLUE))),
        line: Some(Line::none()),
        ..Default::default()
    }];
    if with_line {
        series.push(Series {
            name: "Bars".into(),
            kind: Some(ChartType::Line),
            values: vec![None, None],
            line: Some(Line::solid(ColorRef::rgb(RED), 3.75)),
            fill: Some(Fill::solid(ColorRef::rgb(RED))),
            ..Default::default()
        });
    }
    c.series = series;
    c
}

fn render(c: Chart) -> Image {
    let sh = Shape { id: ShapeId(7), xfrm: Some(Xfrm::new(0.0, 0.0, CHART_W, 360.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn is(img: &Image, x: u32, y: u32, c: Rgba) -> bool {
    let p = img.pixel(x, y);
    p[0].abs_diff(c.r) <= 2 && p[1].abs_diff(c.g) <= 2 && p[2].abs_diff(c.b) <= 2
}

fn dark(img: &Image, x: u32, y: u32) -> bool {
    let p = img.pixel(x, y);
    p[0].max(p[1]).max(p[2]) < 110
}

/// (key ink right edge, text ink left edge) in points for the legend row keyed in colour `c`.
fn row(img: &Image, c: Rgba) -> (f64, f64) {
    let x0 = (CHART_W * 0.6 * SCALE) as u32;
    let w = ((CHART_W * SCALE) as u32).min(img.width);
    let pts: Vec<(u32, u32)> = (0..img.height).flat_map(|y| (x0..w).map(move |x| (x, y))).filter(|(x, y)| is(img, *x, *y, c)).collect();
    assert!(!pts.is_empty(), "no legend key drawn");
    let xmax = pts.iter().map(|p| p.0).max().expect("max");
    let ymin = pts.iter().map(|p| p.1).min().expect("min");
    let ymax = pts.iter().map(|p| p.1).max().expect("max");
    let cy = (ymin + ymax) / 2;
    let band = cy.saturating_sub((6.0 * SCALE) as u32)..(cy + (6.0 * SCALE) as u32).min(img.height);
    let tx = (xmax + 1..w).find(|&x| band.clone().any(|y| dark(img, x, y))).expect("no legend text ink");
    (f64::from(xmax + 1) / SCALE, f64::from(tx) / SCALE)
}

#[test]
fn line_row_text_starts_right_after_the_line_key() {
    let img = render(chart(true));
    let (key_end, text) = row(&img, RED);
    let gap = text - key_end;
    assert!((0.0..=3.0).contains(&gap), "text ink {gap} pt after the line key ink; PowerPoint 0.96 pt (plus this font's ~1 pt larger side bearing)");
}

#[test]
fn bar_row_text_starts_right_after_the_shared_slot() {
    let img = render(chart(true));
    let (key_end, text) = row(&img, BLUE);
    let gap = text - key_end;
    assert!(
        (1.25..=5.0).contains(&gap),
        "text ink {gap} pt after the stretched bar key; PowerPoint 2.64 pt (plus this font's ~1 pt larger side bearing)"
    );
}

#[test]
fn bar_and_line_rows_start_their_text_together() {
    let img = render(chart(true));
    let (_, bar_text) = row(&img, BLUE);
    let (_, line_text) = row(&img, RED);
    assert!(
        (bar_text - line_text).abs() <= 0.5,
        "bar row text at {bar_text} pt, line row text at {line_text} pt; PowerPoint draws them at the same x"
    );
}

#[test]
fn bar_only_legend_gap_is_unchanged() {
    // Guard: a legend with only square keys keeps its own square-key spacing (0.25 em: ~6.25 pt of ink in this font).
    let img = render(chart(false));
    let (key_end, text) = row(&img, BLUE);
    let gap = text - key_end;
    assert!((5.5..=7.0).contains(&gap), "bar-only legend text ink {gap} pt after the square key");
}
