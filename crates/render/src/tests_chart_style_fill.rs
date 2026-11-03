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

/// (top, middle, bottom) colours across the thickness of the longest blue horizontal bar, sampled
/// within that bar's own run of blue pixels.
fn bar_samples(img: &Image) -> ([u8; 4], [u8; 4], [u8; 4]) {
    let (x0, x1, y0, y1) = ((100.0 * SCALE) as u32, (700.0 * SCALE) as u32, (100.0 * SCALE) as u32, (400.0 * SCALE) as u32);
    let counts: Vec<usize> = (y0..y1).map(|y| (x0..x1).filter(|&x| blue(img.pixel(x, y))).count()).collect();
    let y = y0 + mid_of_longest(&counts) as u32;
    let xs: Vec<u32> = (x0..x1).filter(|&x| blue(img.pixel(x, y))).collect();
    let x = (xs[0] + xs[xs.len() - 1]) / 2;
    // Walk out from row `y` only: the other bars cross this column too.
    let (mut top, mut bottom) = (y, y);
    while top > y0 && blue(img.pixel(x, top - 1)) {
        top -= 1;
    }
    while bottom + 1 < y1 && blue(img.pixel(x, bottom + 1)) {
        bottom += 1;
    }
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

/// (top, bottom) colours of the first slice of a two-slice pie (values 1 and 3: the first slice is
/// the quarter from 12 to 3 o'clock), sampled on a vertical line a fifth of the way across it.
fn pie_samples(img: &Image) -> ([u8; 4], [u8; 4]) {
    let (x0, x1, y0, y1) = ((100.0 * SCALE) as u32, (700.0 * SCALE) as u32, (100.0 * SCALE) as u32, (400.0 * SCALE) as u32);
    let pts: Vec<(u32, u32)> = (x0..x1).flat_map(|x| (y0..y1).map(move |y| (x, y))).filter(|&(x, y)| blue(img.pixel(x, y))).collect();
    assert!(!pts.is_empty(), "no blue slice found");
    let (minx, maxx) = (pts.iter().map(|p| p.0).min().unwrap(), pts.iter().map(|p| p.0).max().unwrap());
    let x = minx + (maxx - minx) / 5;
    let ys: Vec<u32> = (y0..y1).filter(|&y| blue(img.pixel(x, y))).collect();
    let (top, bottom) = (ys[0], ys[ys.len() - 1]);
    assert!(bottom - top > 60, "slice too small to sample: {top}..{bottom}");
    (img.pixel(x, top + 3), img.pixel(x, bottom - 3))
}

fn pie_deck(style: u32) -> Presentation {
    let mut p = deck(ChartType::Pie, style, None);
    let sh = &mut Arc::make_mut(&mut p.slides[0]).shapes[0];
    if let ShapeKind::Chart(c) = &mut sh.kind {
        c.categories = vec!["A".into(), "B".into()];
        c.series[0].values = vec![Some(1.0), Some(3.0)];
        c.vary_colors = true;
    }
    p
}

#[test]
fn style_18_pie_slice_gets_the_gradient_over_its_own_box() {
    // PowerPoint lays the gradient over each slice's bounding box (the wedge, centre included):
    // the quarter slice is darkest just above the pie's centre, not halfway down the pie.
    let (top, bottom) = pie_samples(&render(&pie_deck(18)));
    assert!(near(top, 0x3A7BCA, 10), "slice top {} (PowerPoint 3A7BCB)", hex(top));
    assert!(near(bottom, 0x2D5E99, 10), "slice bottom, at the pie centre, {} (PowerPoint 2C5D97)", hex(bottom));
}

#[test]
fn style_2_pie_stays_flat() {
    let (top, bottom) = pie_samples(&render(&pie_deck(2)));
    assert!(near(top, 0x4F81BD, 4) && near(bottom, 0x4F81BD, 4), "style 2 slice: top {} bottom {}", hex(top), hex(bottom));
}
