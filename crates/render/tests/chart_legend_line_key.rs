//! A line chart's legend line key. Measured on PowerPoint's PDF export (18 pt legend text, right
//! legend, markerless line series with no explicit width): the key is as thick as the series' drawn
//! line (2.16 pt for the default style, 3.84 pt for chart style 18, whose lines are 3.75 pt), and the
//! legend text's ink starts 0.96-1.44 pt right of the key's ink, with or without markers.

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, Series};
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

const SCALE: f64 = 4.0;
const CHART_W: f64 = 480.0;
const BLUE: Rgba = Rgba { r: 0x30, g: 0x50, b: 0xC0, a: 255 };
const RED: Rgba = Rgba { r: 0xC0, g: 0x30, b: 0x30, a: 255 };

/// A right-legend line chart whose one series has no values, so its colour appears only in the
/// legend. `style` is `c:style`; `marker` gives the series a circle marker.
fn chart(style: u32, marker: bool) -> Chart {
    let mut c = Chart::sample(if marker { ChartType::LineMarkers } else { ChartType::Line });
    c.title = None;
    c.gridlines = false;
    c.legend = Some("r".into());
    c.text_size = Some(18.0);
    c.style = style;
    c.categories = vec!["A".into(), "B".into()];
    c.y_min = Some(0.0);
    c.y_max = Some(1.0);
    c.series = vec![Series {
        name: "Sales".into(),
        values: vec![None, None],
        // Coloured, but no width of its own: the chart style decides it.
        line: Some(Line { fill: Some(Fill::solid(ColorRef::rgb(BLUE))), ..Default::default() }),
        marker: Some(if marker { "circle" } else { "none" }.to_string()),
        marker_fill: marker.then(|| Fill::solid(ColorRef::rgb(BLUE))),
        ..Default::default()
    }];
    c
}

fn render(c: Chart) -> Image {
    let sh = Shape { id: ShapeId(7), xfrm: Some(Xfrm::new(0.0, 0.0, CHART_W, 360.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

/// Colour within `tol` per channel of `c`.
fn near(img: &Image, x: u32, y: u32, c: Rgba, tol: u8) -> bool {
    let p = img.pixel(x, y);
    p[0].abs_diff(c.r) <= tol && p[1].abs_diff(c.g) <= tol && p[2].abs_diff(c.b) <= tol
}

/// The legend key's ink in points: (x0, x1, thickness at the key's middle column, centre y).
fn key(img: &Image) -> (f64, f64, f64, f64) {
    let x0 = (CHART_W * 0.6 * SCALE) as u32;
    let w = ((CHART_W * SCALE) as u32).min(img.width);
    let pts: Vec<(u32, u32)> = (0..img.height).flat_map(|y| (x0..w).map(move |x| (x, y))).filter(|(x, y)| near(img, *x, *y, BLUE, 40)).collect();
    assert!(!pts.is_empty(), "no legend key drawn");
    let xmin = pts.iter().map(|p| p.0).min().expect("min");
    let xmax = pts.iter().map(|p| p.0).max().expect("max");
    let mid = (xmin + xmax) / 2;
    let col: Vec<u32> = (0..img.height).filter(|y| near(img, mid, *y, BLUE, 40)).collect();
    let (ymin, ymax) = (*col.first().expect("key column"), *col.last().expect("key column"));
    (f64::from(xmin) / SCALE, f64::from(xmax + 1) / SCALE, f64::from(ymax - ymin + 1) / SCALE, f64::from(ymin + ymax + 1) / 2.0 / SCALE)
}

/// Where the legend text's ink starts (points): the first dark pixel right of `from` on the key's row band.
fn text_start(img: &Image, from: f64, cy: f64) -> f64 {
    let (y0, y1) = (((cy - 9.0) * SCALE) as u32, ((cy + 9.0) * SCALE) as u32);
    let x0 = (from * SCALE).ceil() as u32 + 1;
    let w = ((CHART_W * SCALE) as u32).min(img.width);
    (x0..w)
        .find(|x| {
            (y0..y1).any(|y| {
                let p = img.pixel(*x, y);
                p[0].max(p[1]).max(p[2]) < 140
            })
        })
        .map(|x| f64::from(x) / SCALE)
        .expect("legend text drawn")
}

#[test]
fn style_18_line_key_is_as_thick_as_the_plot_line() {
    let (x0, x1, h, _) = key(&render(chart(18, false)));
    assert!((3.25..=4.4).contains(&h), "key {h} pt thick, PowerPoint 3.84 pt (the style's 3.75 pt line)");
    assert!((22.0..=23.75).contains(&(x1 - x0)), "key {} pt long, PowerPoint 22.8 pt", x1 - x0);
}

#[test]
fn default_style_line_key_stays_2_25pt() {
    let (x0, x1, h, _) = key(&render(chart(2, false)));
    assert!((1.75..=2.75).contains(&h), "key {h} pt thick, PowerPoint 2.16 pt");
    assert!((20.75..=22.25).contains(&(x1 - x0)), "key {} pt long, PowerPoint 21.4 pt", x1 - x0);
}

#[test]
fn line_key_text_starts_right_after_the_key() {
    for style in [2, 18] {
        let img = render(chart(style, false));
        let (_, x1, _, cy) = key(&img);
        let gap = text_start(&img, x1, cy) - x1;
        assert!((0.4..=2.0).contains(&gap), "style {style}: text ink {gap} pt after the key, PowerPoint 0.96-1.44 pt");
    }
}

#[test]
fn line_marker_key_text_starts_right_after_the_key() {
    // PowerPoint, lineMarkers at style 18: the text ink 0.96 pt after the key's ink, as without markers.
    let img = render(chart(18, true));
    let (_, x1, _, cy) = key(&img);
    let gap = text_start(&img, x1, cy) - x1;
    assert!((0.4..=2.0).contains(&gap), "text ink {gap} pt after a line+marker key, PowerPoint 0.96 pt");
}

#[test]
fn combo_line_key_text_starts_right_after_the_key() {
    // PowerPoint, combo bar + line legend: the line key's text starts right after the shared key
    // slot, as in a pure line legend (its PDF export: text ink 0.96 pt after the line key's ink).
    let mut c = chart(2, false);
    c.kind = ChartType::Combo;
    c.series[0].kind = Some(ChartType::Line);
    c.series.insert(
        0,
        Series {
            name: "Bars".into(),
            kind: Some(ChartType::Column),
            values: vec![None, None],
            fill: Some(Fill::solid(ColorRef::rgb(RED))),
            line: Some(Line::none()),
            ..Default::default()
        },
    );
    let img = render(c);
    let (_, x1, _, cy) = key(&img);
    let gap = text_start(&img, x1, cy) - x1;
    assert!((0.4..=2.0).contains(&gap), "text ink {gap} pt after a combo legend's line key, PowerPoint 0.96 pt");
}
