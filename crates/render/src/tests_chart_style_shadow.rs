//! Chart styles 17-24 (row 2 of the ECMA-376 §21.2.2.196 style grid) give every bar and bubble the
//! theme's intense effect (`a:effectStyleLst` 3rd entry), as they give them the intense fill. In the
//! measured deck that effect is an outer shadow (blur 3.15 pt, 1.81 pt straight down, black at 35%).
//! Expected greys were measured from PowerPoint's PDF export of style-18 bar and bubble charts at
//! 288 dpi: the pixel straight below the bottom edge on its centre line, `t` points down. The
//! tolerance (15) covers the bar/bubble spread in PowerPoint and the shape-shadow blur rule (sigma =
//! blur / 3), which predicts 175 / 185 / 217 / 244 / 255.

use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_model::ColorTransform;
use deckcraft_model::chart::ChartType;
use deckcraft_model::style::{ColorRef, Effects, Shadow};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};

use crate::Image;
use crate::{RenderOpts, render_slide};

/// Pixels per point.
const SCALE: f64 = 4.0;

/// (t below the edge in points, PowerPoint's grey) under a horizontal bar.
const BAR: [(f64, u8); 5] = [(0.5, 183), (1.0, 196), (2.0, 223), (3.0, 247), (5.0, 255)];
/// The same under a bubble.
const BUBBLE: [(f64, u8); 5] = [(0.5, 182), (1.0, 194), (2.0, 224), (3.0, 247), (5.0, 255)];

fn intense_shadow() -> Effects {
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

fn deck(kind: ChartType, style: u32, effect3: Option<Effects>, legend: bool) -> Presentation {
    let mut p = Presentation::default();
    {
        let m = Arc::make_mut(&mut p.masters[0]);
        m.theme.colors.colors[4] = Rgba::rgb(0x4F, 0x81, 0xBD);
        let e = &mut m.theme.format.effects;
        // Subtle and moderate effects: none, so only the intense one can show.
        e.clear();
        e.push(Effects::default());
        e.push(Effects::default());
        if let Some(e3) = effect3 {
            e.push(e3);
        }
    }
    let mut c = Chart::sample(kind);
    c.series.truncate(1);
    if kind == ChartType::Bubble {
        let s = &mut c.series[0];
        s.x_values = [0.7, 1.8, 2.6].map(Some).to_vec();
        s.values = [2.7, 3.2, 0.8].map(Some).to_vec();
        s.sizes = [10.0, 4.0, 8.0].map(Some).to_vec();
    }
    c.vary_colors = false;
    c.style = style;
    c.palette = String::new();
    c.title = None;
    c.gridlines = false;
    c.minor_gridlines = false;
    c.legend = legend.then(|| "r".into());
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

/// (x, last blue row) of the chart's biggest blue element: the column of the image (inside the
/// chart frame, left of `x_max` points) holding the most blue pixels, walked down from its first
/// blue pixel to the bottom of that run.
fn bottom_edge(img: &Image, x_max: f64) -> (u32, u32) {
    let (x0, x1, y0, y1) = ((100.0 * SCALE) as u32, (x_max * SCALE) as u32, (100.0 * SCALE) as u32, (400.0 * SCALE) as u32);
    let x = (x0..x1).max_by_key(|&x| (y0..y1).filter(|&y| blue(img.pixel(x, y))).count()).unwrap();
    let mut y = (y0..y1).find(|&y| blue(img.pixel(x, y))).expect("no blue element");
    while y + 1 < y1 && blue(img.pixel(x, y + 1)) {
        y += 1;
    }
    (x, y)
}

/// The longest horizontal bar's centre column and bottom edge.
fn bar_bottom_edge(img: &Image) -> (u32, u32) {
    let (x0, x1, y0, y1) = ((100.0 * SCALE) as u32, (700.0 * SCALE) as u32, (100.0 * SCALE) as u32, (400.0 * SCALE) as u32);
    let y = (y0..y1).max_by_key(|&y| (x0..x1).filter(|&x| blue(img.pixel(x, y))).count()).unwrap();
    let xs: Vec<u32> = (x0..x1).filter(|&x| blue(img.pixel(x, y))).collect();
    let x = (xs[0] + xs[xs.len() - 1]) / 2;
    let mut b = y;
    while b + 1 < y1 && blue(img.pixel(x, b + 1)) {
        b += 1;
    }
    (x, b)
}

fn check_below(img: &Image, (x, edge): (u32, u32), table: &[(f64, u8)], what: &str) {
    for &(t, want) in table {
        let px = img.pixel(x, edge + (t * SCALE).round() as u32);
        let grey = px[0].max(px[1]).max(px[2]) - px[0].min(px[1]).min(px[2]);
        assert!(grey <= 6, "{what}: {t} pt below the edge is not a neutral grey: {px:?}");
        assert!(px[1].abs_diff(want) <= 15, "{what}: {t} pt below the edge is {} (PowerPoint {want})", px[1]);
    }
}

#[test]
fn style_18_bar_casts_the_intense_outer_shadow() {
    let img = render(&deck(ChartType::Bar, 18, Some(intense_shadow()), false));
    check_below(&img, bar_bottom_edge(&img), &BAR, "style-18 bar");
}

#[test]
fn style_18_bubble_casts_the_intense_outer_shadow() {
    let img = render(&deck(ChartType::Bubble, 18, Some(intense_shadow()), false));
    check_below(&img, bottom_edge(&img, 700.0), &BUBBLE, "style-18 bubble");
}

#[test]
fn style_2_bar_casts_no_shadow() {
    let img = render(&deck(ChartType::Bar, 2, Some(intense_shadow()), false));
    let (x, edge) = bar_bottom_edge(&img);
    let px = img.pixel(x, edge + (0.5 * SCALE) as u32);
    assert!(px[1] >= 250, "style 2: {px:?} below the bar (PowerPoint: white)");
}

#[test]
fn no_intense_effect_in_the_theme_no_shadow() {
    let img = render(&deck(ChartType::Bar, 18, None, false));
    let (x, edge) = bar_bottom_edge(&img);
    let px = img.pixel(x, edge + (0.5 * SCALE) as u32);
    assert!(px[1] >= 250, "theme without an intense effect: {px:?} below the bar");
}

#[test]
fn style_18_legend_key_casts_no_shadow() {
    let img = render(&deck(ChartType::Bar, 18, Some(intense_shadow()), true));
    // The legend sits right of the plot: its key is the only blue right of the bars' far end.
    let x_lo = (0..(700.0 * SCALE) as u32).rev().find(|&x| ((100.0 * SCALE) as u32..(400.0 * SCALE) as u32).any(|y| blue(img.pixel(x, y)))).unwrap();
    // Walk left over the key to its centre column.
    let (mut x0, y_any) = (x_lo, ((100.0 * SCALE) as u32..(400.0 * SCALE) as u32).find(|&y| blue(img.pixel(x_lo, y))).unwrap());
    while blue(img.pixel(x0 - 1, y_any)) {
        x0 -= 1;
    }
    let x = (x0 + x_lo) / 2;
    let mut edge = y_any;
    while blue(img.pixel(x, edge + 1)) {
        edge += 1;
    }
    let px = img.pixel(x, edge + (0.5 * SCALE) as u32);
    assert!(x0 > (500.0 * SCALE) as u32, "found the bars, not the legend key, at x {x0}");
    assert!(px[1] >= 250, "legend key: {px:?} below it (PowerPoint: white)");
}
