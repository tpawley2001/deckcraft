//! Chart styles 17-24 paint a pie or doughnut legend key with the same theme intense fill as its
//! slice (ECMA-376 §21.2.2.196 row 2; `a:fillStyleLst` idx 3, `phClr` = the point colour), laid out
//! over the key's own square, and a point with its own `c:dPt` fill shows that fill in its key.
//! Expected colours were measured from PowerPoint's PDF export of a style-18 doughnut (accents
//! 4F81BD C0504D 9BBB59 8064A2) down the centre of each legend key.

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

fn deck(kind: ChartType, style: u32, point_fill: Option<(usize, Fill)>) -> Presentation {
    let mut p = Presentation::default();
    {
        let m = Arc::make_mut(&mut p.masters[0]);
        m.theme.colors.colors[4] = Rgba::rgb(0x4F, 0x81, 0xBD);
        m.theme.colors.colors[5] = Rgba::rgb(0xC0, 0x50, 0x4D);
        m.theme.colors.colors[6] = Rgba::rgb(0x9B, 0xBB, 0x59);
        m.theme.colors.colors[7] = Rgba::rgb(0x80, 0x64, 0xA2);
        let f = &mut m.theme.format.fills;
        while f.len() < 3 {
            f.push(Fill::solid(ColorRef::scheme(SchemeSlot::PhClr)));
        }
        f[2] = intense();
    }
    let mut c = Chart::sample(kind);
    c.series.truncate(1);
    c.series[0].point_fills = point_fill.into_iter().collect();
    c.vary_colors = true;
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

/// A pixel of the accent-1 colour.
fn blue(px: [u8; 4]) -> bool {
    px[2] as i32 > px[0] as i32 + 60 && px[2] as i32 > px[1] as i32 + 30
}
fn red(px: [u8; 4]) -> bool {
    px[0] as i32 > px[1] as i32 + 60 && px[0] as i32 > px[2] as i32 + 60
}
fn green(px: [u8; 4]) -> bool {
    px[1] as i32 > px[0] as i32 + 15 && px[1] as i32 > px[2] as i32 + 50
}
fn purple(px: [u8; 4]) -> bool {
    px[2] as i32 > px[1] as i32 + 40 && px[0] as i32 > px[1] as i32 + 15 && (px[2] as i32) < px[0] as i32 + 60
}
/// The explicit point fill used below (a vivid orange no palette colour comes near).
fn orange(px: [u8; 4]) -> bool {
    px[0] > 200 && (100..170).contains(&px[1]) && px[2] < 60
}

fn near(px: [u8; 4], hex: u32, tol: u8) -> bool {
    let (r, g, b) = ((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
    px[0].abs_diff(r) <= tol && px[1].abs_diff(g) <= tol && px[2].abs_diff(b) <= tol
}

fn hex(px: [u8; 4]) -> String {
    format!("{:02X}{:02X}{:02X}", px[0], px[1], px[2])
}

/// (top, middle, bottom) colours down the centre of the legend key whose pixels satisfy `is`: the
/// right-most run of such columns (the legend sits right of the plot).
fn key_samples(img: &Image, is: fn([u8; 4]) -> bool) -> ([u8; 4], [u8; 4], [u8; 4]) {
    let (x0, x1, y0, y1) = ((100.0 * SCALE) as u32, (700.0 * SCALE) as u32, (100.0 * SCALE) as u32, (400.0 * SCALE) as u32);
    let cols: Vec<u32> = (x0..x1).filter(|&x| (y0..y1).any(|y| is(img.pixel(x, y)))).collect();
    let last = *cols.last().expect("key colour not drawn");
    let mut first = last;
    while cols.contains(&(first - 1)) {
        first -= 1;
    }
    let x = (first + last) / 2;
    let ys: Vec<u32> = (y0..y1).filter(|&y| is(img.pixel(x, y))).collect();
    let (top, bottom) = (ys[0], ys[ys.len() - 1]);
    assert!(last - first < 60 && bottom - top < 60, "right-most run is not a legend key: x {first}..{last}, y {top}..{bottom}");
    assert!(bottom - top > 10, "legend key too small to sample: {top}..{bottom}");
    (img.pixel(x, top + 1), img.pixel(x, (top + bottom) / 2), img.pixel(x, bottom - 1))
}

type Probe = (&'static str, fn([u8; 4]) -> bool, [u32; 3]);

/// Category, pixel class, PowerPoint's (top, middle, bottom).
const PPT: [Probe; 4] = [
    ("Q1", blue, [0x3A7CCB, 0x3771B7, 0x2D5F9B]),
    ("Q2", red, [0xCE3B37, 0xBB3835, 0x9E2E2B]),
    ("Q3", green, [0x9CC746, 0x8FB442, 0x789836]),
    ("Q4", purple, [0x7B57A8, 0x705097, 0x5E427F]),
];

fn check_gradient_keys(kind: ChartType) {
    let img = render(&deck(kind, 18, None));
    for (cat, is, [t, m, b]) in PPT {
        let (top, mid, bottom) = key_samples(&img, is);
        assert!(near(bottom, b, 12), "{cat} key bottom {} (PowerPoint {b:06X})", hex(bottom));
        assert!(near(mid, m, 8), "{cat} key middle {} (PowerPoint {m:06X})", hex(mid));
        assert!(near(top, t, 12), "{cat} key top {} (PowerPoint {t:06X})", hex(top));
    }
}

#[test]
fn style_18_doughnut_legend_keys_carry_each_slices_gradient() {
    check_gradient_keys(ChartType::Doughnut);
}

#[test]
fn style_18_pie_legend_keys_carry_each_slices_gradient() {
    check_gradient_keys(ChartType::Pie);
}

#[test]
fn style_2_pie_legend_keys_stay_flat() {
    let img = render(&deck(ChartType::Pie, 2, None));
    for (cat, is, flat) in [("Q1", blue as fn([u8; 4]) -> bool, 0x4F81BD), ("Q2", red, 0xC0504D), ("Q3", green, 0x9BBB59), ("Q4", purple, 0x8064A2)] {
        let (top, mid, bottom) = key_samples(&img, is);
        for (what, px) in [("top", top), ("middle", mid), ("bottom", bottom)] {
            assert!(near(px, flat, 4), "style 2 {cat} key {what} {} should be flat {flat:06X}", hex(px));
        }
    }
}

#[test]
fn style_18_pie_key_shows_a_points_own_solid_fill_flat() {
    let own = Fill::solid(ColorRef::rgb(Rgba::rgb(0xF0, 0x8C, 0x10)));
    let img = render(&deck(ChartType::Pie, 18, Some((2, own))));
    let (top, mid, bottom) = key_samples(&img, orange);
    for (what, px) in [("top", top), ("middle", mid), ("bottom", bottom)] {
        assert!(near(px, 0xF08C10, 4), "Q3 key {what} {} should be its own fill F08C10, flat", hex(px));
    }
    // The other keys keep the style gradient.
    let (top, _, bottom) = key_samples(&img, blue);
    assert!(near(top, 0x3A7CCB, 12) && near(bottom, 0x2D5F9B, 12), "Q1 key top {} bottom {}", hex(top), hex(bottom));
}
