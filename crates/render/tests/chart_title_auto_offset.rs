//! An automatically placed chart title sits lower than the top of the layout area: on PowerPoint's
//! own PDF export of Calibri column/line charts (18 pt and 18.62 pt titles) the title's ink baseline is
//! 2.5 pt below where it was drawn before this change, while the plot stays where it was.

use deckcraft_color::Rgba;
use deckcraft_model::chart::ChartType;
use deckcraft_model::style::ColorRef;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};
use std::sync::Arc;

const SCALE: f64 = 4.0;
const RED: Rgba = Rgba { r: 0xE0, g: 0x10, b: 0x10, a: 255 };
/// The band the title is drawn in, in points from the top of the chart.
const BAND: f64 = 37.0;
/// The title's ink bottom (pt from the chart's top) before this change, measured on this deck.
const OLD_BOTTOM: f64 = 33.0;
/// The top of the tallest column (pt from the chart's top), unchanged by this change.
const PLOT_TOP: f64 = 40.5;

fn render() -> Image {
    let mut c = Chart::sample(ChartType::Column);
    c.title = Some("Chart Title".into());
    c.title_size = Some(18.0);
    c.title_bold = Some(true);
    c.legend = None;
    c.text_color = Some(ColorRef::rgb(RED));
    let mut p = Presentation::default();
    for m in &mut p.masters {
        Arc::make_mut(m).theme.fonts.minor.latin = "Calibri".to_string();
    }
    let sh = Shape { id: ShapeId(7), xfrm: Some(Xfrm::new(0.0, 0.0, 640.0, 427.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

/// (title ink bottom, top of the topmost non-red saturated pixel below the title band), in points.
fn measure() -> (f64, f64) {
    let img = render();
    let band = ((BAND * SCALE) as u32).min(img.height);
    let px = |x: u32, y: u32| img.pixel(x, y);
    let red = |x: u32, y: u32| {
        let p = px(x, y);
        p[0] > 0x80 && p[1] < 0x50 && p[2] < 0x50
    };
    let coloured = |x: u32, y: u32| {
        let p = px(x, y);
        let (mx, mn) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
        mx - mn > 60 && !red(x, y)
    };
    let bottom = (0..band).rev().find(|&y| (0..img.width).any(|x| red(x, y))).expect("a title");
    let plot = (band..img.height).find(|&y| (0..img.width).any(|x| coloured(x, y))).expect("columns");
    (f64::from(bottom + 1) / SCALE, f64::from(plot) / SCALE)
}

#[test]
fn title_sits_2_5_pt_lower() {
    let (bottom, _) = measure();
    let want = OLD_BOTTOM + 2.5;
    assert!((bottom - want).abs() <= 0.4, "title ink bottom {bottom} pt, PowerPoint {want} pt");
}

#[test]
fn plot_does_not_move() {
    let (_, plot) = measure();
    assert!((plot - PLOT_TOP).abs() <= 0.25, "columns start at {plot} pt, were at {PLOT_TOP} pt");
}
