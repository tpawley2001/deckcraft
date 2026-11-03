//! Chart styles 17-24 paint a bar series' legend key with the same theme intense fill as its bars
//! (ECMA-376 §21.2.2.196 row 2; `a:fillStyleLst` idx 3, `phClr` = the series colour), laid out over
//! the key's own square. Expected colours were measured from PowerPoint's PDF export of a style-18
//! bar chart (accent 1 4F81BD) down the centre of its legend key: 3A7CCB at the top row, 3670B6 in
//! the middle, 2C5D99 at the bottom row.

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
    c.legend = Some("r".into());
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

fn near(px: [u8; 4], hex: u32, tol: u8) -> bool {
    let (r, g, b) = ((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
    px[0].abs_diff(r) <= tol && px[1].abs_diff(g) <= tol && px[2].abs_diff(b) <= tol
}

fn hex(px: [u8; 4]) -> String {
    format!("{:02X}{:02X}{:02X}", px[0], px[1], px[2])
}

/// (top, middle, bottom) colours down the centre of the legend key: the right-most run of blue
/// columns (the legend sits right of the plot).
fn key_samples(img: &Image) -> ([u8; 4], [u8; 4], [u8; 4]) {
    let (x0, x1, y0, y1) = ((100.0 * SCALE) as u32, (700.0 * SCALE) as u32, (100.0 * SCALE) as u32, (400.0 * SCALE) as u32);
    let cols: Vec<u32> = (x0..x1).filter(|&x| (y0..y1).any(|y| blue(img.pixel(x, y)))).collect();
    let last = *cols.last().expect("no blue drawn");
    let mut first = last;
    while cols.contains(&(first - 1)) {
        first -= 1;
    }
    let x = (first + last) / 2;
    let ys: Vec<u32> = (y0..y1).filter(|&y| blue(img.pixel(x, y))).collect();
    let (top, bottom) = (ys[0], ys[ys.len() - 1]);
    assert!(last - first < 60 && bottom - top < 60, "right-most blue is not a legend key: x {first}..{last}, y {top}..{bottom}");
    assert!(bottom - top > 10, "legend key too small to sample: {top}..{bottom}");
    (img.pixel(x, top + 1), img.pixel(x, (top + bottom) / 2), img.pixel(x, bottom - 1))
}

#[test]
fn style_18_column_legend_key_runs_from_the_dark_stop_at_its_bottom_to_the_light_stop_at_its_top() {
    let (top, mid, bottom) = key_samples(&render(&deck(ChartType::Column, 18, None)));
    assert!(near(bottom, 0x2C5D99, 12), "key bottom {} (PowerPoint 2C5D99)", hex(bottom));
    assert!(near(mid, 0x3670B6, 8), "key middle {} (PowerPoint 3670B6)", hex(mid));
    assert!(near(top, 0x3A7CCB, 12), "key top {} (PowerPoint 3A7CCB)", hex(top));
}

#[test]
fn style_18_horizontal_bar_legend_key_gets_the_same_gradient() {
    let (top, mid, bottom) = key_samples(&render(&deck(ChartType::Bar, 18, None)));
    assert!(near(bottom, 0x2C5D99, 12), "key bottom {} (PowerPoint 2C5D99)", hex(bottom));
    assert!(near(mid, 0x3670B6, 8), "key middle {} (PowerPoint 3670B6)", hex(mid));
    assert!(near(top, 0x3A7CCB, 12), "key top {} (PowerPoint 3A7CCB)", hex(top));
}

#[test]
fn style_2_legend_key_stays_flat() {
    let (top, mid, bottom) = key_samples(&render(&deck(ChartType::Column, 2, None)));
    for (what, px) in [("top", top), ("middle", mid), ("bottom", bottom)] {
        assert!(near(px, 0x4F81BD, 4), "style 2 key {what} {} should be flat 4F81BD", hex(px));
    }
}

#[test]
fn style_18_keeps_an_explicit_solid_series_fill_flat_in_the_legend() {
    let solid = Fill::solid(ColorRef::rgb(Rgba::rgb(0x20, 0x40, 0xE0)));
    let (top, _, bottom) = key_samples(&render(&deck(ChartType::Column, 18, Some(solid))));
    assert!(near(top, 0x2040E0, 4) && near(bottom, 0x2040E0, 4), "explicit fill key: top {} bottom {}", hex(top), hex(bottom));
}
