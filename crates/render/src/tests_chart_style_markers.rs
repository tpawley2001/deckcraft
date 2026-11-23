//! Chart styles 17-24 (row 2 of the ECMA-376 §21.2.2.196 style grid) paint automatic line and
//! scatter markers the way they paint bars: the theme's intense fill (`a:fillStyleLst` 3rd entry,
//! `phClr` = the series colour) laid over the marker's own box, and the theme's intense effect
//! (`a:effectStyleLst` 3rd entry) outer shadow under it. A markers-only scatter series (series line
//! `a:noFill`) with no `c:size` draws its markers at size 10 in these styles (size 7 elsewhere).
//!
//! Measured on PowerPoint's PDF export of a style-18 markers-only scatter (accent 1 = 4F81BD,
//! automatic diamond): 10.75 pt tip to tip (style 2: 7.75 pt); interior light at the top (~3B7BC8)
//! and dark at the bottom (~2F63A2); greys straight below the bottom tip on its centre line
//! 197 / 212 / 238 at 0.5 / 1 / 2 pt.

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

/// One markers-only scatter series (accent 1, automatic diamond) at (0.7, 2.7), (1.8, 3.2),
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
    c.legend = None;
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

/// The topmost marker (the point at y = 3.2): (centre column, top row, bottom row) of its blue
/// run down the column through its top tip.
fn top_marker(img: &Image) -> (u32, u32, u32) {
    let (x0, x1, y0, y1) = ((100.0 * SCALE) as u32, (700.0 * SCALE) as u32, (100.0 * SCALE) as u32, (400.0 * SCALE) as u32);
    let (x, top) = (y0..y1).find_map(|y| (x0..x1).filter(|&x| blue(img.pixel(x, y))).next_back().map(|x| (x, y))).expect("no marker");
    // The tip may be a few pixels wide: take the middle of that first blue row.
    let first = (x0..=x).find(|&xx| blue(img.pixel(xx, top))).unwrap();
    let cx = (first + x) / 2;
    let mut bottom = top;
    while bottom + 1 < y1 && blue(img.pixel(cx, bottom + 1)) {
        bottom += 1;
    }
    (cx, top, bottom)
}

fn extent_pt(img: &Image) -> f64 {
    let (_, top, bottom) = top_marker(img);
    (bottom - top + 1) as f64 / SCALE
}

fn grey_below(img: &Image, t: f64) -> u8 {
    let (cx, _, bottom) = top_marker(img);
    let px = img.pixel(cx, bottom + (t * SCALE).round() as u32);
    ((px[0] as u32 + px[1] as u32 + px[2] as u32) / 3) as u8
}

/// Blue channel at 25 % and 75 % of the marker's height on its centre column.
fn top_and_bottom_blue(img: &Image) -> (i32, i32) {
    let (cx, top, bottom) = top_marker(img);
    let h = bottom - top;
    (img.pixel(cx, top + h / 4)[2] as i32, img.pixel(cx, top + 3 * h / 4)[2] as i32)
}

#[test]
fn style_18_markers_only_scatter_draws_automatic_markers_at_size_10() {
    let e = extent_pt(&render(&deck(18, None)));
    assert!((e - 10.75).abs() <= 0.75, "tip to tip {e} pt, PowerPoint 10.75 pt");
}

#[test]
fn style_18_marker_takes_the_intense_gradient_light_at_top_dark_at_bottom() {
    let (top, bottom) = top_and_bottom_blue(&render(&deck(18, None)));
    assert!(top - bottom >= 12, "blue top {top} bottom {bottom}: PowerPoint ~195 -> ~170");
}

#[test]
fn style_18_marker_casts_the_intense_shadow_below_it() {
    let img = render(&deck(18, None));
    for (t, want) in [(0.5, 197u8), (1.0, 212)] {
        let g = grey_below(&img, t);
        assert!((g as i32 - want as i32).abs() <= 20, "{t} pt below the tip: grey {g}, PowerPoint {want}");
    }
}

#[test]
fn style_18_explicit_size_7_keeps_size_7_but_still_gets_the_gradient() {
    let img = render(&deck(18, Some(7.0)));
    let e = extent_pt(&img);
    assert!((e - 7.75).abs() <= 0.75, "tip to tip {e} pt, want 7.75 pt");
    let (top, bottom) = top_and_bottom_blue(&img);
    assert!(top - bottom >= 8, "blue top {top} bottom {bottom}: gradient expected");
}

#[test]
fn style_2_markers_stay_size_7_flat_and_unshadowed() {
    let img = render(&deck(2, None));
    let e = extent_pt(&img);
    assert!((e - 7.75).abs() <= 0.75, "tip to tip {e} pt, PowerPoint 7.75 pt");
    let (top, bottom) = top_and_bottom_blue(&img);
    assert!((top - bottom).abs() <= 3, "style 2 marker should be flat: {top} vs {bottom}");
    assert!(grey_below(&img, 1.0) >= 250, "style 2 casts no shadow");
}
