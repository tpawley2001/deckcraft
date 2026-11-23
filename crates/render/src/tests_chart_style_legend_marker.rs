//! The legend key of a markers-only scatter series in chart styles 17-24 (row 2 of the ECMA-376
//! §21.2.2.196 style grid) is the marker PowerPoint draws in the plot: size 10 with no `c:size`, and
//! the theme's intense fill over the key's box. Measured on PowerPoint's PDF export of a style-18
//! markers-only scatter (accent 1 = 4F81BD, automatic diamond, right legend): key 10.44 x 10.62 pt,
//! light at the top and dark at the bottom (ours drew 7.9 pt flat 4F81BD).

use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_model::chart::ChartType;
use deckcraft_model::style::{ColorRef, Effects, Fill, Gradient, GradientShape, GradientStop, Line, Shadow};
use deckcraft_model::{Chart, ColorTransform, Presentation, SchemeSlot, Shape, ShapeId, ShapeKind, Xfrm};

use crate::Image;
use crate::{RenderOpts, render_slide};

/// Pixels per point.
const SCALE: f64 = 4.0;

fn ph(shade: i32, sat: i32) -> ColorRef {
    ColorRef::scheme(SchemeSlot::PhClr).with(ColorTransform::Shade(shade)).with(ColorTransform::SatMod(sat))
}

/// The intense fill of the measured deck's theme.
fn intense_fill() -> Fill {
    Fill::Gradient(Gradient {
        stops: vec![
            GradientStop { pos: 0.0, color: ph(51000, 130000) },
            GradientStop { pos: 0.8, color: ph(93000, 130000) },
            GradientStop { pos: 1.0, color: ph(94000, 135000) },
        ],
        shape: GradientShape::Linear { angle: 270.0, scaled: false },
        flip: None,
        rotate_with_shape: true,
        tile: [0.0; 4],
    })
}

/// The intense effect of the measured deck's theme.
fn intense_effect() -> Effects {
    Effects {
        outer_shadow: Some(Shadow {
            color: ColorRef::rgb(Rgba::BLACK).with(ColorTransform::Alpha(35_000)),
            blur: 40_000.0 / 12_700.0,
            dist: 23_000.0 / 12_700.0,
            dir: 90.0,
            inner: false,
            sx: 1.0,
            sy: 1.0,
            kx: 0.0,
            ky: 0.0,
            align: String::new(),
            rotate_with_shape: false,
        }),
        ..Default::default()
    }
}

/// One markers-only scatter series, right legend, (accent 1, automatic diamond) at (0.7, 2.7), (1.8, 3.2),
/// (2.6, 0.8), as in the measured deck.
fn deck(style: u32, size: Option<f64>) -> Presentation {
    let mut p = Presentation::default();
    {
        let m = Arc::make_mut(&mut p.masters[0]);
        m.theme.colors.colors[4] = Rgba::rgb(0x4F, 0x81, 0xBD);
        let f = &mut m.theme.format.fills;
        while f.len() < 3 {
            f.push(Fill::solid(ColorRef::scheme(SchemeSlot::PhClr)));
        }
        f[2] = intense_fill();
        let e = &mut m.theme.format.effects;
        e.clear();
        e.push(Effects::default());
        e.push(Effects::default());
        e.push(intense_effect());
    }
    let mut c = Chart::sample(ChartType::Scatter);
    c.series.truncate(1);
    {
        let s = &mut c.series[0];
        s.x_values = [0.7, 1.8, 2.6].map(Some).to_vec();
        s.values = [2.7, 3.2, 0.8].map(Some).to_vec();
        s.line = Some(Line { fill: Some(Fill::None), width: Some(3.75), ..Default::default() });
        s.marker = None;
        s.marker_size = size;
        s.marker_fill = None;
        s.marker_line = None;
    }
    c.vary_colors = false;
    c.style = style;
    c.palette = String::new();
    c.title = None;
    c.legend = Some("r".to_string());
    c.gridlines = false;
    c.minor_gridlines = false;
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(100.0, 100.0, 600.0, 300.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

fn render(p: &Presentation) -> Image {
    render_slide(p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn blue(px: [u8; 4]) -> bool {
    px[2] as i32 > px[0] as i32 + 60 && px[2] as i32 > px[1] as i32 + 30
}

/// The legend key: the bounding box (x0, y0, x1, y1) of the blue pixels within 15 pt left of the
/// rightmost blue column in the chart frame (the legend sits right of the plot; its text is black).
fn legend_key(img: &Image) -> (u32, u32, u32, u32) {
    let (fx0, fx1, fy0, fy1) = ((100.0 * SCALE) as u32, (700.0 * SCALE) as u32, (100.0 * SCALE) as u32, (400.0 * SCALE) as u32);
    let xr = (fx0..fx1).rev().find(|&x| (fy0..fy1).any(|y| blue(img.pixel(x, y)))).expect("no legend key");
    let xl = xr - (15.0 * SCALE) as u32;
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for y in fy0..fy1 {
        for x in xl..=xr {
            if blue(img.pixel(x, y)) {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    (x0, y0, x1, y1)
}

fn key_height_pt(img: &Image) -> f64 {
    let (_, y0, _, y1) = legend_key(img);
    (y1 - y0 + 1) as f64 / SCALE
}

/// Blue channel at 25 % and 75 % of the key's height on its centre column.
fn key_top_and_bottom_blue(img: &Image) -> (i32, i32) {
    let (x0, y0, x1, y1) = legend_key(img);
    let (cx, h) = ((x0 + x1) / 2, y1 - y0);
    (img.pixel(cx, y0 + h / 4)[2] as i32, img.pixel(cx, y0 + 3 * h / 4)[2] as i32)
}

#[test]
fn style_18_markers_only_scatter_legend_key_is_size_10() {
    let h = key_height_pt(&render(&deck(18, None)));
    assert!((h - 10.75).abs() <= 0.75, "legend key {h} pt tall, PowerPoint 10.6 pt");
}

#[test]
fn style_18_markers_only_scatter_legend_key_takes_the_intense_gradient() {
    let (top, bottom) = key_top_and_bottom_blue(&render(&deck(18, None)));
    assert!(top - bottom >= 12, "legend key blue top {top} bottom {bottom}: gradient expected");
}

#[test]
fn style_18_explicit_size_7_legend_key_stays_size_7() {
    let h = key_height_pt(&render(&deck(18, Some(7.0))));
    assert!((h - 7.75).abs() <= 0.75, "legend key {h} pt tall, want 7.75 pt");
}

#[test]
fn style_2_legend_key_stays_size_7_and_flat() {
    let img = render(&deck(2, None));
    let h = key_height_pt(&img);
    assert!((h - 7.75).abs() <= 0.75, "legend key {h} pt tall, want 7.75 pt");
    let (top, bottom) = key_top_and_bottom_blue(&img);
    assert!((top - bottom).abs() <= 3, "style 2 key should be flat: {top} vs {bottom}");
}
