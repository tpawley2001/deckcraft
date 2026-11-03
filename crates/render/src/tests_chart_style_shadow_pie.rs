//! Chart styles 17-24 give every pie and doughnut slice the theme's intense effect (`a:effectStyleLst`
//! 3rd entry), as they give them the intense fill. In the measured deck that effect is an outer shadow
//! (blur 3.15 pt, 1.81 pt straight down, black at 35%). Expected greys were measured from PowerPoint's
//! PDF export of a style-18 doughnut at 288 dpi, in the column 3 pt right of the doughnut's centre,
//! `t` points below the last coloured row (the same rule `check_below` applies here). Below the ring's
//! outer edge the profile matches PowerPoint's style-18 column shadow (181/200/230/249 at 0.25/1/2/3 pt).
//! Inside the hole, below the ring's inner top edge, PowerPoint's shadow is broader and lighter near
//! the edge: the hole is concave, so the shadow of the ring on both sides reaches into it. A
//! `sigma = blur / 3` shape shadow offset the full distance is darker and wider than both profiles
//! near the edge (172/181/210/240 at 0.5/1/2/3 pt).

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

/// (t below the outer edge in points, PowerPoint's grey).
const PROFILE: [(f64, u8); 5] = [(0.5, 189), (1.0, 202), (2.0, 229), (3.0, 247), (5.0, 255)];

/// (t below the hole's inner top edge in points, PowerPoint's grey).
const HOLE_PROFILE: [(f64, u8); 5] = [(0.5, 190), (1.0, 195), (2.0, 206), (3.0, 218), (5.0, 233)];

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

fn deck(kind: ChartType, style: u32, effect3: Option<Effects>) -> Presentation {
    let mut p = Presentation::default();
    {
        let m = Arc::make_mut(&mut p.masters[0]);
        m.theme.colors.colors[4] = Rgba::rgb(0x4F, 0x81, 0xBD);
        m.theme.colors.colors[5] = Rgba::rgb(0xC0, 0x50, 0x4D);
        m.theme.colors.colors[6] = Rgba::rgb(0x9B, 0xBB, 0x59);
        m.theme.colors.colors[7] = Rgba::rgb(0x80, 0x64, 0xA2);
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

/// A slice pixel: clearly coloured, never grey, white or black.
fn coloured(px: [u8; 4]) -> bool {
    px[0].max(px[1]).max(px[2]) - px[0].min(px[1]).min(px[2]) > 40
}

/// A column 3 pt right of the pie's vertical centre line (clear of the slice border at 12 o'clock),
/// with the coloured rows down it.
fn probe_column(img: &Image) -> (u32, Vec<u32>) {
    let (x0, x1, y0, y1) = ((100.0 * SCALE) as u32, (700.0 * SCALE) as u32, (100.0 * SCALE) as u32, (400.0 * SCALE) as u32);
    let xs: Vec<u32> = (x0..x1).filter(|&x| (y0..y1).any(|y| coloured(img.pixel(x, y)))).collect();
    assert!(!xs.is_empty(), "no pie drawn");
    let x = (xs[0] + xs[xs.len() - 1]) / 2 + (3.0 * SCALE) as u32;
    (x, (y0..y1).filter(|&y| coloured(img.pixel(x, y))).collect())
}

fn check_below(img: &Image, x: u32, edge: u32, profile: &[(f64, u8)], what: &str) {
    for &(t, want) in profile {
        let px = img.pixel(x, edge + (t * SCALE).round() as u32);
        let grey = px[0].max(px[1]).max(px[2]) - px[0].min(px[1]).min(px[2]);
        assert!(grey <= 6, "{what}: {t} pt below the edge is not a neutral grey: {px:?}");
        assert!(px[1].abs_diff(want) <= 15, "{what}: {t} pt below the edge is {} (PowerPoint {want})", px[1]);
    }
}

#[test]
fn style_18_doughnut_casts_the_intense_shadow_below_the_ring() {
    let img = render(&deck(ChartType::Doughnut, 18, Some(intense_shadow())));
    let (x, ys) = probe_column(&img);
    check_below(&img, x, *ys.last().unwrap(), &PROFILE, "below the doughnut");
}

#[test]
fn style_18_doughnut_casts_the_intense_shadow_into_its_hole() {
    let img = render(&deck(ChartType::Doughnut, 18, Some(intense_shadow())));
    let (x, ys) = probe_column(&img);
    // The end of the first run of slice pixels from the top: the ring's inner top edge.
    let inner = ys.windows(2).find(|w| w[1] > w[0] + 1).map(|w| w[0]).expect("no doughnut hole on the centre line");
    check_below(&img, x, inner, &HOLE_PROFILE, "inside the doughnut hole");
}

#[test]
fn style_18_pie_casts_the_intense_shadow() {
    let img = render(&deck(ChartType::Pie, 18, Some(intense_shadow())));
    let (x, ys) = probe_column(&img);
    check_below(&img, x, *ys.last().unwrap(), &PROFILE, "below the pie");
}

#[test]
fn style_2_doughnut_casts_no_shadow() {
    let img = render(&deck(ChartType::Doughnut, 2, Some(intense_shadow())));
    let (x, ys) = probe_column(&img);
    let px = img.pixel(x, ys.last().unwrap() + (0.5 * SCALE) as u32);
    assert!(px[1] >= 250, "style 2: {px:?} below the ring (PowerPoint: white)");
}

#[test]
fn no_intense_effect_in_the_theme_no_shadow() {
    let img = render(&deck(ChartType::Doughnut, 18, None));
    let (x, ys) = probe_column(&img);
    let px = img.pixel(x, ys.last().unwrap() + (0.5 * SCALE) as u32);
    assert!(px[1] >= 250, "theme without an intense effect: {px:?} below the ring");
}
