//! Radar charts are sized and toned like PowerPoint's. Measured from PowerPoint's (Microsoft 365) PDF export
//! of a radar chart with no `c:spPr` anywhere (implicit format): frame 480 x 320 pt, auto title, right legend,
//! 4 categories, one series, axis 0..10: outer ring radius 108.9 pt, centre 179.4 pt below the frame top,
//! rings and spokes drawn in 868686 (the grey PowerPoint gives every implicit-format chart line).
use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_model::chart::ChartType;
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};

use crate::{Image, RenderOpts, render_slide};

const SCALE: f64 = 4.0;
const FX: f64 = 120.0;
const FY: f64 = 110.0;

fn solid(r: u8, g: u8, b: u8) -> Line {
    Line { fill: Some(Fill::solid(ColorRef::rgb(Rgba::rgb(r, g, b)))), ..Default::default() }
}

/// The measured deck's chart: radar with markers, one series "Sales", 18 pt chart text.
fn chart() -> Chart {
    let mut c = Chart::sample(ChartType::RadarMarkers);
    c.title = Some("Sales".into());
    c.legend = Some("r".into());
    c.categories = ["1st Qtr", "2nd Qtr", "3rd Qtr", "4th Qtr"].iter().map(ToString::to_string).collect();
    c.series.truncate(1);
    c.series[0].name = "Sales".into();
    c.series[0].values = vec![Some(8.2), Some(3.2), Some(1.4), Some(1.2)];
    c.series[0].line = Some(solid(0, 160, 0));
    c.vary_colors = false;
    c.chart_text_size = Some(18.0);
    c.gridlines = true;
    c.cat_gridlines = true;
    c.implicit_format = true;
    c
}

fn render(c: Chart) -> Image {
    let mut p = Presentation::default();
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(FX, FY, 480.0, 320.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn px(img: &Image, x: u32, y: u32) -> [u8; 4] {
    img.pixel(x, y)
}

fn red(p: [u8; 4]) -> bool {
    p[0] > 180 && p[1] < 90 && p[2] < 90
}

/// Bounding box (pt, slide coords) of the pure-red outer rings: (x0, y0, x1, y1).
fn ring_box(img: &Image) -> (f64, f64, f64, f64) {
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for y in 0..img.height {
        for x in 0..img.width {
            if red(px(img, x, y)) {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    assert!(x1 > 0, "no ring drawn in the gridline's own colour");
    let s = SCALE;
    (x0 as f64 / s, y0 as f64 / s, (x1 + 1) as f64 / s, (y1 + 1) as f64 / s)
}

/// Rings in the file's own line colour (red) and spokes in theirs (blue): PowerPoint uses `c:majorGridlines`'
/// `c:spPr` line of each axis.
fn coloured() -> Chart {
    let mut c = chart();
    c.gridline_line = Some(solid(255, 0, 0));
    c.cat_gridline_line = Some(solid(0, 0, 255));
    c
}

#[test]
fn radar_radius_and_centre_match_powerpoint() {
    let img = render(coloured());
    let (_, y0, _, y1) = ring_box(&img);
    let radius = (y1 - y0) / 2.0;
    let cy = (y0 + y1) / 2.0 - FY;
    assert!((radius - 108.9).abs() <= 3.0, "outer ring radius {radius:.1} pt, PowerPoint 108.9");
    assert!((cy - 179.4).abs() <= 3.0, "radar centre {cy:.1} pt below the frame top, PowerPoint 179.4");
}

#[test]
fn radar_uses_the_files_own_gridline_lines() {
    let img = render(coloured());
    let (x0, y0, x1, y1) = ring_box(&img);
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    // The bottom spoke, halfway out (the series only reaches 14 % of the radius there).
    let y = ((cy + (y1 - cy) * 0.6) * SCALE) as u32;
    let x = (cx * SCALE) as u32;
    let blue = (x.saturating_sub(4)..=x + 4).any(|x| {
        let p = px(&img, x, y);
        p[2] > 180 && p[0] < 90 && p[1] < 90
    });
    assert!(blue, "the spoke should take c:catAx/c:majorGridlines' own line colour");
}

/// The darkest pixel across the bottom spoke halfway out (the series doesn't cover it).
fn spoke_tone(c: Chart) -> u8 {
    let (x0, y0, x1, y1) = ring_box(&render(coloured()));
    let img = render(c);
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let y = ((cy + (y1 - cy) * 0.6) * SCALE) as u32;
    let x = (cx * SCALE) as u32;
    (x.saturating_sub(6)..=x + 6).map(|x| px(&img, x, y)[1]).min().unwrap()
}

#[test]
fn implicit_format_radar_lines_are_powerpoint_grey() {
    // 868686 at 0.75 pt drawn 3 px wide at 4x: the core pixel is 0x86 (+- antialiasing).
    let t = spoke_tone(chart());
    assert!((0x76..=0x96).contains(&t), "implicit-format spoke tone {t:#x}, PowerPoint 0x86");
}

#[test]
fn styled_radar_without_lines_keeps_light_grey() {
    let mut c = chart();
    c.implicit_format = false;
    let t = spoke_tone(c);
    assert!((0xC9..=0xE0).contains(&t), "styled-chart spoke tone {t:#x}, expected the light D9D9D9 default");
}
