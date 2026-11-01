//! Default series colours follow the chart's `c:style` number (ECMA-376 §21.2.2.196): column
//! `(style - 1) % 8` of the 6 × 8 style grid is grayscale (0), colorful (1) or monochrome of
//! accent 1–6 (2–7). Expected colours for style 12 were measured from PowerPoint's own PDF export
//! of a deck whose theme accent 2 is 9F2936 (four series, darkest first).

use deckcraft_color::Rgba;
use deckcraft_model::chart::ChartType;
use deckcraft_model::resolve::Ctx;
use deckcraft_model::{Chart, Presentation};

const ACCENT2: Rgba = Rgba { r: 0x9F, g: 0x29, b: 0x36, a: 255 };

fn deck() -> Presentation {
    let mut p = Presentation::default();
    let m = std::sync::Arc::make_mut(&mut p.masters[0]);
    m.theme.colors.colors[5] = ACCENT2;
    p
}

fn four_series(style: u32) -> Chart {
    let mut c = Chart::sample(ChartType::Column);
    while c.series.len() < 4 {
        let s = c.series[0].clone();
        c.series.push(s);
    }
    c.series.truncate(4);
    for s in &mut c.series {
        s.fill = None;
    }
    c.style = style;
    c.palette = String::new();
    c
}

fn close(a: Rgba, hex: u32, tol: u8) -> bool {
    let (r, g, b) = ((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
    a.r.abs_diff(r) <= tol && a.g.abs_diff(g) <= tol && a.b.abs_diff(b) <= tol
}

#[test]
fn style_12_is_monochrome_accent2_as_powerpoint_draws_it() {
    let p = deck();
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let c = four_series(12);
    let want = [0x7C1E28, 0x942632, 0xB16F73, 0xCFB0B1];
    for (i, w) in want.iter().enumerate() {
        let got = crate::chart::series_color(&ctx, &c, i);
        assert!(close(got, *w, 8), "series {i}: got {:02X}{:02X}{:02X}, PowerPoint {w:06X}", got.r, got.g, got.b);
    }
}

#[test]
fn style_2_stays_colorful() {
    let p = deck();
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let c = four_series(2);
    assert_eq!(crate::chart::series_color(&ctx, &c, 1), ACCENT2, "style 2 series 1 is accent 2 itself");
}

#[test]
fn style_1_is_grayscale() {
    let p = deck();
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let c = four_series(1);
    for i in 0..4 {
        let g = crate::chart::series_color(&ctx, &c, i);
        assert!(g.r.abs_diff(g.g) <= 2 && g.g.abs_diff(g.b) <= 2, "series {i} should be grey: {g:?}");
    }
}

// Worker: add per the spec - style 3 (mono accent1), style 8 (mono accent6), an explicit series
// fill beating the style, n = 1 giving the accent itself, and percent-stacked series-level
// showVal labels being drawn (render a slide and look for label glyph pixels in each segment).
