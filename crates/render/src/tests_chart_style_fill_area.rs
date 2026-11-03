//! Chart styles 17-24 (row 2 of the ECMA-376 §21.2.2.196 style grid) paint area series and
//! bubbles that have no fill of their own with the theme's intense fill (`a:fillStyleLst` idx 3),
//! `phClr` = the series colour, as bars already are. PowerPoint lays the gradient over each area
//! series' own bounding box (its top edge down to the lowest point of its lower edge), not over the
//! plot area, and over each bubble's own box. Expected colours were measured from PowerPoint's PDF
//! export of style-18 decks: a stacked-area series (accent 2, C0504D) spanning 12..44 is BD3835 at
//! value 30 and A12F2C at value 15; accent-1 (4F81BD) bubbles run 3A7CCB (top) -> 3670B6 (middle)
//! -> 2D5E9A (bottom). Doughnut slices take it over each slice's own box, as pie slices do: a
//! style-18 accent-2 slice spanning y 325..513 pt runs CE3B37 (top) -> B93734 (middle) -> 9D2E2B.

use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_model::chart::ChartType;
use deckcraft_model::style::{ColorRef, Fill, Gradient, GradientShape, GradientStop};
use deckcraft_model::{Chart, ColorTransform, Presentation, SchemeSlot, Shape, ShapeId, ShapeKind, Xfrm};

use crate::Image;
use crate::{RenderOpts, render_slide};

const SCALE: f64 = 3.0;

fn ph(shade: i32, sat: i32) -> ColorRef {
    ColorRef::scheme(SchemeSlot::PhClr).with(ColorTransform::Shade(shade)).with(ColorTransform::SatMod(sat))
}

/// The intense fill of the measured decks' theme.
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

fn deck(c: Chart) -> Presentation {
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
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(100.0, 100.0, 600.0, 300.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

fn base(kind: ChartType, style: u32) -> Chart {
    let mut c = Chart::sample(kind);
    c.vary_colors = false;
    c.style = style;
    c.palette = String::new();
    c.title = None;
    c.legend = None;
    c.gridlines = false;
    c.minor_gridlines = false;
    c
}

/// A stacked area chart: series 1 (accent 1) 32, 32, 28, 12, 15; series 2 (accent 2) 12, 12, 12,
/// 21, 28 on top of it, so series 2 spans 44 (top) down to 12 (its lowest lower edge).
fn stacked_area(style: u32) -> Presentation {
    let mut c = base(ChartType::StackedArea, style);
    c.categories = (1..=5).map(|i| format!("C{i}")).collect();
    c.series.truncate(2);
    assert_eq!(c.series.len(), 2, "the sample has two series");
    c.series[0].values = [32.0, 32.0, 28.0, 12.0, 15.0].map(Some).to_vec();
    c.series[1].values = [12.0, 12.0, 12.0, 21.0, 28.0].map(Some).to_vec();
    for s in &mut c.series {
        s.fill = None;
    }
    deck(c)
}

fn render(p: &Presentation) -> Image {
    render_slide(p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn blue(px: [u8; 4]) -> bool {
    px[2] as i32 > px[0] as i32 + 60 && px[2] as i32 > px[1] as i32 + 30
}

fn red(px: [u8; 4]) -> bool {
    px[0] as i32 > px[1] as i32 + 60 && px[0] as i32 > px[2] as i32 + 60
}

fn near(px: [u8; 4], hex: u32, tol: u8) -> bool {
    let (r, g, b) = ((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
    px[0].abs_diff(r) <= tol && px[1].abs_diff(g) <= tol && px[2].abs_diff(b) <= tol
}

fn hex(px: [u8; 4]) -> String {
    format!("{:02X}{:02X}{:02X}", px[0], px[1], px[2])
}

/// The column an eighth of the way across the blue area (inside the flat first segment, where
/// series 1 runs 32..0 and series 2 runs 44..32) and each series' first and last pixel on it.
struct AreaColumn {
    blue: (u32, u32),
    red: (u32, u32),
    x: u32,
}

fn area_column(img: &Image) -> AreaColumn {
    let (x0, x1, y0, y1) = ((100.0 * SCALE) as u32, (700.0 * SCALE) as u32, (100.0 * SCALE) as u32, (400.0 * SCALE) as u32);
    let xs: Vec<u32> = (x0..x1).filter(|&x| (y0..y1).any(|y| blue(img.pixel(x, y)))).collect();
    assert!(!xs.is_empty(), "no blue area found");
    let x = xs[0] + (xs[xs.len() - 1] - xs[0]) / 8;
    let run = |f: fn([u8; 4]) -> bool| {
        let ys: Vec<u32> = (y0..y1).filter(|&y| f(img.pixel(x, y))).collect();
        assert!(ys.len() > 30, "area too small to sample at x={x}");
        (ys[0], ys[ys.len() - 1])
    };
    AreaColumn { blue: run(blue), red: run(red), x }
}

#[test]
fn style_18_area_series_take_the_gradient_over_their_own_bounding_box() {
    let img = render(&stacked_area(18));
    let a = area_column(&img);
    let (bt, bb) = a.blue;
    // Series 1 spans 32..0: its own box is exactly this run.
    assert!(near(img.pixel(a.x, bb - 3), 0x2D5E99, 10), "series 1 bottom {} (dark stop 2C5D97)", hex(img.pixel(a.x, bb - 3)));
    assert!(near(img.pixel(a.x, (bt + bb) / 2), 0x3670B5, 8), "series 1 middle {} (PowerPoint 3670B5)", hex(img.pixel(a.x, (bt + bb) / 2)));
    assert!(near(img.pixel(a.x, bt + 3), 0x3A7BCA, 10), "series 1 top {} (PowerPoint 3A7BCB)", hex(img.pixel(a.x, bt + 3)));
    // Series 2 spans 44..12 (its box), though this column only shows 44..32: its bottom here is
    // 62.5% of the way up its box (C03A36), not the dark stop a per-column or per-run gradient gives.
    let (rt, rb) = a.red;
    assert!(near(img.pixel(a.x, rt + 3), 0xCE3B37, 10), "series 2 top {} (PowerPoint CF3B37)", hex(img.pixel(a.x, rt + 3)));
    assert!(
        near(img.pixel(a.x, rb - 2), 0xC03A36, 8),
        "series 2 bottom at value 32 {} (PowerPoint BD3835 at 30, C03A36 at 32)",
        hex(img.pixel(a.x, rb - 2))
    );
}

#[test]
fn style_2_area_stays_flat() {
    let img = render(&stacked_area(2));
    let a = area_column(&img);
    for y in [a.blue.0 + 3, (a.blue.0 + a.blue.1) / 2, a.blue.1 - 3] {
        assert!(near(img.pixel(a.x, y), 0x4F81BD, 4), "style 2 series 1 {} should be flat 4F81BD", hex(img.pixel(a.x, y)));
    }
    for y in [a.red.0 + 3, a.red.1 - 3] {
        assert!(near(img.pixel(a.x, y), 0xC0504D, 4), "style 2 series 2 {} should be flat C0504D", hex(img.pixel(a.x, y)));
    }
}

fn bubbles(style: u32) -> Presentation {
    let mut c = base(ChartType::Bubble, style);
    c.series.truncate(1);
    let s = &mut c.series[0];
    s.fill = None;
    s.x_values = [0.7, 1.8, 2.6].map(Some).to_vec();
    s.values = [2.7, 3.2, 0.8].map(Some).to_vec();
    s.sizes = [10.0, 4.0, 8.0].map(Some).to_vec();
    deck(c)
}

/// (top, middle, bottom) colours on the vertical centre line of the biggest blue bubble.
fn bubble_samples(img: &Image) -> ([u8; 4], [u8; 4], [u8; 4]) {
    let (x0, x1, y0, y1) = ((100.0 * SCALE) as u32, (700.0 * SCALE) as u32, (100.0 * SCALE) as u32, (400.0 * SCALE) as u32);
    let counts: Vec<usize> = (x0..x1).map(|x| (y0..y1).filter(|&y| blue(img.pixel(x, y))).count()).collect();
    let max = *counts.iter().max().unwrap();
    assert!(max > 60, "no bubble big enough to sample");
    let first = counts.iter().position(|&n| n == max).unwrap();
    let run = counts[first..].iter().take_while(|&&n| n == max).count();
    let x = x0 + (first + run / 2) as u32;
    let ys: Vec<u32> = (y0..y1).filter(|&y| blue(img.pixel(x, y))).collect();
    // The column through the biggest bubble's centre may cross no other bubble: keep the run
    // around the longest stretch only.
    let (top, bottom) = (ys[0], ys[ys.len() - 1]);
    assert_eq!((bottom - top + 1) as usize, ys.len(), "column crosses two bubbles");
    (img.pixel(x, top + 3), img.pixel(x, (top + bottom) / 2), img.pixel(x, bottom - 3))
}

#[test]
fn style_18_bubbles_take_the_gradient_over_each_bubble() {
    let (top, mid, bottom) = bubble_samples(&render(&bubbles(18)));
    assert!(near(top, 0x3A7BCA, 10), "bubble top {} (PowerPoint 3A7CCB)", hex(top));
    assert!(near(mid, 0x3670B5, 8), "bubble middle {} (PowerPoint 3670B6)", hex(mid));
    assert!(near(bottom, 0x2D5E99, 10), "bubble bottom {} (PowerPoint 2D5E9A)", hex(bottom));
}

#[test]
fn style_2_bubbles_stay_flat() {
    let (top, mid, bottom) = bubble_samples(&render(&bubbles(2)));
    for (what, px) in [("top", top), ("middle", mid), ("bottom", bottom)] {
        assert!(near(px, 0x4F81BD, 4), "style 2 bubble {what} {} should be flat 4F81BD", hex(px));
    }
}

/// A two-slice doughnut (values 1 and 3): the first slice is the quarter ring from 12 to 3 o'clock.
fn doughnut(style: u32) -> Presentation {
    let mut c = base(ChartType::Doughnut, style);
    c.series.truncate(1);
    c.categories = vec!["A".into(), "B".into()];
    c.series[0].values = vec![Some(1.0), Some(3.0)];
    c.series[0].fill = None;
    c.vary_colors = true;
    c.hole_size = 0.5;
    deck(c)
}

/// (top, bottom) of the quarter-ring slice: just inside its top edge near 12 o'clock, and just
/// inside its bottom edge near 3 o'clock (where the slice reaches the doughnut's centre line).
fn doughnut_samples(img: &Image) -> ([u8; 4], [u8; 4]) {
    let (x0, x1, y0, y1) = ((100.0 * SCALE) as u32, (700.0 * SCALE) as u32, (100.0 * SCALE) as u32, (400.0 * SCALE) as u32);
    let pts: Vec<(u32, u32)> = (x0..x1).flat_map(|x| (y0..y1).map(move |y| (x, y))).filter(|&(x, y)| blue(img.pixel(x, y))).collect();
    assert!(!pts.is_empty(), "no blue slice found");
    let (minx, maxx) = (pts.iter().map(|p| p.0).min().unwrap(), pts.iter().map(|p| p.0).max().unwrap());
    let col = |x: u32| -> Vec<u32> { (y0..y1).filter(|&y| blue(img.pixel(x, y))).collect() };
    let left = col(minx + (maxx - minx) / 10);
    let right = col(maxx - (maxx - minx) / 10);
    assert!(left.len() > 30 && right.len() > 30, "slice too small to sample");
    let (xl, xr) = (minx + (maxx - minx) / 10, maxx - (maxx - minx) / 10);
    (img.pixel(xl, left[0] + 3), img.pixel(xr, right[right.len() - 1] - 4))
}

#[test]
fn style_18_doughnut_slice_gets_the_gradient_over_its_own_box() {
    // Over the slice's own box the quarter ring is darkest at 3 o'clock (its bottom); over the
    // whole doughnut's box 3 o'clock would be the middle colour (3670B5).
    let (top, bottom) = doughnut_samples(&render(&doughnut(18)));
    assert!(near(top, 0x3A7BCA, 10), "slice top {} (PowerPoint 3A7BCB)", hex(top));
    assert!(near(bottom, 0x2D5E99, 10), "slice bottom at 3 o'clock {} (PowerPoint 2C5D97)", hex(bottom));
}

#[test]
fn style_2_doughnut_stays_flat() {
    let (top, bottom) = doughnut_samples(&render(&doughnut(2)));
    assert!(near(top, 0x4F81BD, 4) && near(bottom, 0x4F81BD, 4), "style 2 slice: top {} bottom {}", hex(top), hex(bottom));
}
