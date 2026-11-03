//! Chart styles 17-24 (row 2 of the ECMA-376 §21.2.2.196 style grid) paint a bar that has no fill
//! of its own with the theme's intense fill (`a:fillStyleLst` idx 3), `phClr` = the series colour,
//! laid out over that bar's own box. Expected colours were measured from PowerPoint's PDF export of
//! a style-18 deck whose theme has the intense fill built in [`intense`]: for accent 1 (4F81BD) the
//! bar runs from 2C5D97 at its bottom (stop 0) through 3670B5 halfway to 3A7BCB at its top, for
//! columns and for horizontal bars alike (the 270° angle does not turn with the bar direction).

use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_model::chart::ChartType;
use deckcraft_model::style::{ColorRef, Fill, Gradient, GradientShape, GradientStop};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_model::{ColorTransform, SchemeSlot};

use crate::Image;
use crate::{RenderOpts, render_slide};

const SCALE: f64 = 3.0;

fn ph(shade: i32, sat: i32) -> ColorRef {
    ColorRef::scheme(SchemeSlot::PhClr).with(ColorTransform::Shade(shade)).with(ColorTransform::SatMod(sat))
}

/// The intense fill of the measured deck's theme.
fn intense() -> Fill {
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

fn deck(kind: ChartType, style: u32, explicit: Option<Fill>) -> Presentation {
    let mut p = Presentation::default();
    {
        let m = Arc::make_mut(&mut p.masters[0]);
        m.theme.colors.colors[4] = Rgba::rgb(0x4F, 0x81, 0xBD);
        m.theme.colors.colors[5] = Rgba::rgb(0xC0, 0x50, 0x4D);
        m.theme.colors.colors[6] = Rgba::rgb(0x9B, 0xBB, 0x59);
        let f = &mut m.theme.format.fills;
        while f.len() < 3 {
            f.push(Fill::solid(ColorRef::scheme(SchemeSlot::PhClr)));
        }
        f[2] = intense();
    }
    let mut c = Chart::sample(kind);
    c.series.truncate(1);
    c.series[0].fill = explicit;
    c.vary_colors = false;
    c.style = style;
    c.palette = String::new();
    c.title = None;
    c.legend = None;
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(100.0, 100.0, 600.0, 300.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

fn render(p: &Presentation) -> Image {
    render_slide(p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

/// A pixel of the accent-1 series: clearly blue, never an axis grey, label or the white plot.
fn blue(px: [u8; 4]) -> bool {
    px[2] as i32 > px[0] as i32 + 60 && px[2] as i32 > px[1] as i32 + 30
}

/// The middle of the longest run of `true` in `v`.
fn mid_of_longest(v: &[usize]) -> usize {
    let max = v.iter().copied().max().unwrap_or(0);
    assert!(max > 0, "no bar found");
    let (mut best, mut best_len, mut start) = (0, 0, None);
    for (i, n) in v.iter().chain(std::iter::once(&0)).enumerate() {
        match (start, *n == max) {
            (None, true) => start = Some(i),
            (Some(s), false) => {
                if i - s > best_len {
                    best = s;
                    best_len = i - s;
                }
                start = None;
            }
            _ => {}
        }
    }
    best + best_len / 2
}

/// (top, middle, bottom) colours of the tallest blue column, sampled on its centre line a few
/// pixels inside its top and bottom edges.
fn column_samples(img: &Image) -> ([u8; 4], [u8; 4], [u8; 4]) {
    let (x0, x1, y0, y1) = ((100.0 * SCALE) as u32, (700.0 * SCALE) as u32, (100.0 * SCALE) as u32, (400.0 * SCALE) as u32);
    let counts: Vec<usize> = (x0..x1).map(|x| (y0..y1).filter(|&y| blue(img.pixel(x, y))).count()).collect();
    let x = x0 + mid_of_longest(&counts) as u32;
    let ys: Vec<u32> = (y0..y1).filter(|&y| blue(img.pixel(x, y))).collect();
    let (top, bottom) = (ys[0], ys[ys.len() - 1]);
    assert!(bottom - top > 60, "column too short to sample: {top}..{bottom}");
    (img.pixel(x, top + 3), img.pixel(x, (top + bottom) / 2), img.pixel(x, bottom - 3))
}

/// (top, middle, bottom) colours across the thickness of the longest blue horizontal bar.
fn bar_samples(img: &Image) -> ([u8; 4], [u8; 4], [u8; 4]) {
    let (x0, x1, y0, y1) = ((100.0 * SCALE) as u32, (700.0 * SCALE) as u32, (100.0 * SCALE) as u32, (400.0 * SCALE) as u32);
    let counts: Vec<usize> = (y0..y1).map(|y| (x0..x1).filter(|&x| blue(img.pixel(x, y))).count()).collect();
    let y = y0 + mid_of_longest(&counts) as u32;
    let xs: Vec<u32> = (x0..x1).filter(|&x| blue(img.pixel(x, y))).collect();
    let x = (xs[0] + xs[xs.len() - 1]) / 2;
    let ys: Vec<u32> = (y0..y1).filter(|&yy| blue(img.pixel(x, yy))).collect();
    let (top, bottom) = (ys[0], ys[ys.len() - 1]);
    assert!(bottom - top > 20, "bar too thin to sample: {top}..{bottom}");
    (img.pixel(x, top + 2), img.pixel(x, (top + bottom) / 2), img.pixel(x, bottom - 2))
}

fn near(px: [u8; 4], hex: u32, tol: u8) -> bool {
    let (r, g, b) = ((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
    px[0].abs_diff(r) <= tol && px[1].abs_diff(g) <= tol && px[2].abs_diff(b) <= tol
}

fn hex(px: [u8; 4]) -> String {
    format!("{:02X}{:02X}{:02X}", px[0], px[1], px[2])
}

#[test]
fn style_18_column_runs_from_the_dark_stop_at_its_bottom_to_the_light_stop_at_its_top() {
    let (top, mid, bottom) = column_samples(&render(&deck(ChartType::Column, 18, None)));
    assert!(near(bottom, 0x2D5E99, 10), "bottom {} (PowerPoint 2C5D97 at the edge)", hex(bottom));
    assert!(near(mid, 0x3670B5, 8), "middle {} (PowerPoint 3670B5)", hex(mid));
    assert!(near(top, 0x3A7BCA, 10), "top {} (PowerPoint 3A7BCB)", hex(top));
}

#[test]
fn style_18_horizontal_bar_shades_across_its_thickness_dark_at_the_bottom_edge() {
    let (top, mid, bottom) = bar_samples(&render(&deck(ChartType::Bar, 18, None)));
    assert!(near(bottom, 0x2D5E99, 10), "bottom edge {} (PowerPoint 2C5D97 at stop 0)", hex(bottom));
    assert!(near(mid, 0x3670B5, 10), "middle {} (PowerPoint 3670B5)", hex(mid));
    assert!(near(top, 0x3A7BCA, 10), "top edge {} (PowerPoint 3A7BCB)", hex(top));
}

#[test]
fn style_2_columns_stay_flat() {
    let (top, mid, bottom) = column_samples(&render(&deck(ChartType::Column, 2, None)));
    for (what, px) in [("top", top), ("middle", mid), ("bottom", bottom)] {
        assert!(near(px, 0x4F81BD, 4), "style 2 {what} {} should be flat 4F81BD", hex(px));
    }
}

#[test]
fn style_18_keeps_an_explicit_solid_series_fill_flat() {
    let solid = Fill::solid(ColorRef::rgb(Rgba::rgb(0x20, 0x40, 0xE0)));
    let (top, _, bottom) = column_samples(&render(&deck(ChartType::Column, 18, Some(solid))));
    assert!(near(top, 0x2040E0, 4) && near(bottom, 0x2040E0, 4), "explicit fill: top {} bottom {}", hex(top), hex(bottom));
}
