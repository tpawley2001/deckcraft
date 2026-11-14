//! An automatic marker on a series whose line is `noFill` is outlined at 0.75 pt with a round join,
//! not at the series line width. Measured on PowerPoint's PDF export of a scatter chart whose
//! series has `<a:ln w="28575"><a:noFill/></a:ln>` and no `c:marker`: the 7 pt automatic diamond
//! (6.96 pt across) is stroked `0.75 w` `1 j`, so it paints ~7.75 pt tall. With a visible series line
//! the outline keeps the series width (`chart_marker_symbols.rs`, 10.25 pt for 2.25 pt).

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, Series};
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

const SCALE: f64 = 4.0;
const COL: Rgba = Rgba { r: 0x30, g: 0x50, b: 0xC0, a: 255 };

/// One series, one point, automatic marker; its line 2.25 pt in `COL`, visible or `noFill`.
fn chart(line_visible: bool) -> Chart {
    let mut c = Chart::sample(ChartType::LineMarkers);
    c.title = None;
    c.legend = None;
    c.gridlines = false;
    c.y_hidden = true;
    c.categories = vec![String::new()];
    c.y_min = Some(0.0);
    c.y_max = Some(2.0);
    let mut line = Line::solid(ColorRef::rgb(COL), 2.25);
    if !line_visible {
        line.fill = Some(Fill::None);
    }
    c.series = vec![Series {
        name: "Series 1".into(),
        values: vec![Some(1.0)],
        line: Some(line),
        fill: Some(Fill::solid(ColorRef::rgb(COL))),
        ..Default::default()
    }];
    c
}

fn render(c: Chart) -> Image {
    let sh = Shape { id: ShapeId(7), xfrm: Some(Xfrm::new(0.0, 0.0, 480.0, 400.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

/// Height in points of the pixels within 2 levels of `COL`.
fn marker_height(img: &Image) -> f64 {
    let ys: Vec<u32> = (0..img.height)
        .filter(|&y| {
            (0..img.width).any(|x| {
                let p = img.pixel(x, y);
                p[0].abs_diff(COL.r) <= 2 && p[1].abs_diff(COL.g) <= 2 && p[2].abs_diff(COL.b) <= 2
            })
        })
        .collect();
    assert!(!ys.is_empty(), "no marker drawn");
    f64::from(ys[ys.len() - 1] - ys[0] + 1) / SCALE
}

#[test]
fn nofill_series_line_gives_a_thin_marker_outline() {
    let h = marker_height(&render(chart(false)));
    // PowerPoint: 7 pt diamond + 0.75 pt round-join outline = 7.75 pt.
    assert!((7.0..=8.25).contains(&h), "automatic diamond on a noFill series is {h} pt tall, PowerPoint ~7.75 pt");
}

#[test]
fn visible_series_line_keeps_the_series_width_outline() {
    let h = marker_height(&render(chart(true)));
    // Unchanged: 7 + 2.25 * sqrt(2) = 10.18 pt (miter join).
    assert!((9.0..=11.0).contains(&h), "automatic diamond on a 2.25 pt line is {h} pt tall, expected ~10.2 pt");
}
