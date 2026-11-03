//! A bubble series' legend key is one filled circle in the bubbles' paint (no line, no marker
//! symbol); for chart styles 17-24 it carries the theme intense gradient (ECMA-376 §21.2.2.196 row 2)
//! laid out over the dot. Expected values were measured from PowerPoint's PDF export of a style-18
//! single-series bubble chart (accent 1 4F81BD): a 10 pt circle, 3B7CCA / 3670B6 / 2E609D down its
//! vertical centre line.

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

fn deck(style: u32, explicit: Option<Fill>) -> Presentation {
    let mut p = Presentation::default();
    {
        let m = Arc::make_mut(&mut p.masters[0]);
        m.theme.colors.colors[4] = Rgba::rgb(0x4F, 0x81, 0xBD);
        let f = &mut m.theme.format.fills;
        while f.len() < 3 {
            f.push(Fill::solid(ColorRef::scheme(SchemeSlot::PhClr)));
        }
        f[2] = intense();
    }
    let mut c = Chart::sample(ChartType::Bubble);
    c.series.truncate(1);
    let s = &mut c.series[0];
    s.fill = explicit;
    s.x_values = [0.7, 1.8, 2.6].map(Some).to_vec();
    s.values = [2.7, 3.2, 0.8].map(Some).to_vec();
    s.sizes = [10.0, 4.0, 8.0].map(Some).to_vec();
    c.vary_colors = false;
    c.style = style;
    c.palette = String::new();
    c.title = None;
    c.legend = Some("r".into());
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(100.0, 100.0, 600.0, 300.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

fn render(p: &Presentation) -> Image {
    render_slide(p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

/// A pixel of the series colour (any shade of it): clearly blue.
fn blue(px: [u8; 4]) -> bool {
    px[2] as i32 > px[0] as i32 + 60 && px[2] as i32 > px[1] as i32 + 30
}

fn near(px: [u8; 4], hex: u32, tol: u8) -> bool {
    let (r, g, b) = ((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
    px[0].abs_diff(r) <= tol && px[1].abs_diff(g) <= tol && px[2].abs_diff(b) <= tol
}

fn hex(px: [u8; 4]) -> String {
    format!("{:02X}{:02X}{:02X}", px[0], px[1], px[2])
}

struct Key {
    x0: u32,
    x1: u32,
    y0: u32,
    y1: u32,
    cx: u32,
}

/// The legend key: the right-most connected run of blue columns (the legend sits right of the plot),
/// bounded vertically on its centre column.
fn key(img: &Image) -> Key {
    let (x0, x1, y0, y1) = ((100.0 * SCALE) as u32, (700.0 * SCALE) as u32, (100.0 * SCALE) as u32, (400.0 * SCALE) as u32);
    let cols: Vec<u32> = (x0..x1).filter(|&x| (y0..y1).any(|y| blue(img.pixel(x, y)))).collect();
    let last = *cols.last().expect("no blue drawn");
    let mut first = last;
    while cols.contains(&(first - 1)) {
        first -= 1;
    }
    let cx = (first + last) / 2;
    let ys: Vec<u32> = (y0..y1).filter(|&y| blue(img.pixel(cx, y))).collect();
    // Keep the run of rows around the middle of the key only.
    let mid = ys[ys.len() / 2];
    let (mut top, mut bottom) = (mid, mid);
    while ys.contains(&(top - 1)) {
        top -= 1;
    }
    while ys.contains(&(bottom + 1)) {
        bottom += 1;
    }
    Key { x0: first, x1: last, y0: top, y1: bottom, cx }
}

fn row_width(img: &Image, k: &Key, y: u32) -> u32 {
    (k.x0..=k.x1).filter(|&x| blue(img.pixel(x, y))).count() as u32
}

fn assert_round_10pt(img: &Image, k: &Key) {
    let (w, h) = ((k.x1 - k.x0 + 1) as f64 / SCALE, (k.y1 - k.y0 + 1) as f64 / SCALE);
    assert!((8.5..=11.5).contains(&w), "key is {w:.1} pt wide (PowerPoint: a 10 pt dot, no line)");
    assert!((8.5..=11.5).contains(&h), "key is {h:.1} pt high (PowerPoint: a 10 pt dot)");
    // A circle is narrow near its top and bottom (chord at 10% of the diameter = 0.6 d); a square
    // or diamond-on-a-line is not.
    let d = k.y1 - k.y0;
    let widest = (k.y0..=k.y1).map(|y| row_width(img, k, y)).max().unwrap();
    for y in [k.y0 + d / 10, k.y1 - d / 10] {
        let rw = row_width(img, k, y);
        assert!((rw as f64) < 0.8 * widest as f64, "row {y}: {rw} px of {widest}: key is not round");
    }
    let mid = row_width(img, k, (k.y0 + k.y1) / 2);
    assert!(mid as f64 >= 0.9 * widest as f64, "middle row {mid} px of {widest}: key is not a filled dot");
}

#[test]
fn style_18_bubble_legend_key_is_a_10pt_dot() {
    let img = render(&deck(18, None));
    let k = key(&img);
    assert_round_10pt(&img, &k);
}

#[test]
fn style_18_bubble_legend_dot_carries_the_bubbles_gradient() {
    let img = render(&deck(18, None));
    let k = key(&img);
    let (top, mid, bottom) = (img.pixel(k.cx, k.y0 + 2), img.pixel(k.cx, (k.y0 + k.y1) / 2), img.pixel(k.cx, k.y1 - 2));
    assert!(near(top, 0x3B7CCA, 12), "dot top {} (PowerPoint 3B7CCA)", hex(top));
    assert!(near(mid, 0x3670B6, 8), "dot middle {} (PowerPoint 3670B6)", hex(mid));
    assert!(near(bottom, 0x2E609D, 12), "dot bottom {} (PowerPoint 2E609D)", hex(bottom));
}

#[test]
fn style_2_bubble_legend_dot_is_round_and_flat() {
    let img = render(&deck(2, None));
    let k = key(&img);
    assert_round_10pt(&img, &k);
    let mid = img.pixel(k.cx, (k.y0 + k.y1) / 2);
    assert!(near(mid, 0x4F81BD, 4), "style 2 dot {} should be flat 4F81BD", hex(mid));
}

#[test]
fn explicit_solid_bubble_fill_keeps_the_dot_flat() {
    let solid = Fill::solid(ColorRef::rgb(Rgba::rgb(0x20, 0x40, 0xE0)));
    let img = render(&deck(18, Some(solid)));
    let k = key(&img);
    let (top, bottom) = (img.pixel(k.cx, k.y0 + 2), img.pixel(k.cx, k.y1 - 2));
    assert!(near(top, 0x2040E0, 4) && near(bottom, 0x2040E0, 4), "explicit fill dot: top {} bottom {}", hex(top), hex(bottom));
}
