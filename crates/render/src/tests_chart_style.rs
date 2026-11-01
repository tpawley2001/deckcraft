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

fn accent(p: &Presentation, k: usize) -> Rgba {
    p.masters[0].theme.colors.colors[4 + k - 1]
}

#[test]
fn style_3_is_monochrome_accent1_and_style_8_accent6() {
    let p = deck();
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    for (style, k) in [(3, 1), (8, 6), (19, 1), (48, 6)] {
        let a = accent(&p, k);
        let c = four_series(style);
        let got: Vec<Rgba> = (0..4).map(|i| crate::chart::series_color(&ctx, &c, i)).collect();
        let lum = |x: Rgba| x.to_hsl().2;
        assert!(lum(got[0]) < lum(a) && lum(got[1]) < lum(a), "style {style}: two shades of accent {k} first: {got:?}");
        assert!(lum(got[2]) > lum(a) && lum(got[3]) > lum(a), "style {style}: then two tints: {got:?}");
        assert!(got.windows(2).all(|w| lum(w[0]) < lum(w[1])), "style {style}: darkest first: {got:?}");
    }
}

#[test]
fn style_2_is_accent1_to_accent4_for_four_series() {
    let p = deck();
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let c = four_series(2);
    for i in 0..4 {
        assert_eq!(crate::chart::series_color(&ctx, &c, i), accent(&p, i + 1), "series {i}");
    }
}

#[test]
fn one_monochrome_series_is_the_accent_itself() {
    let p = deck();
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let mut c = four_series(12);
    c.series.truncate(1);
    c.vary_colors = false;
    assert_eq!(crate::chart::series_color(&ctx, &c, 0), ACCENT2);
    // Two to six series stay accent 2's hue and run darkest to lightest.
    for n in 2..=6 {
        let mut c = four_series(12);
        while c.series.len() < n {
            let s = c.series[0].clone();
            c.series.push(s);
        }
        c.series.truncate(n);
        let l: Vec<f64> = (0..n).map(|i| crate::chart::series_color(&ctx, &c, i).to_hsl().2).collect();
        assert!(l.windows(2).all(|w| w[0] < w[1]), "{n} series: {l:?}");
    }
}

#[test]
fn an_explicit_palette_or_series_fill_beats_the_style() {
    use deckcraft_model::style::{ColorRef, Fill};
    let p = deck();
    let ctx = Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let mut c = four_series(12);
    c.palette = "colorful2".into();
    assert_eq!(crate::chart::series_color(&ctx, &c, 0), accent(&p, 1), "a colorStyle palette wins");
    c.palette = "monochrome2".into();
    c.style = 2;
    let want = [0x7C1E28, 0x942632, 0xB16F73, 0xCFB0B1];
    for (i, w) in want.iter().enumerate() {
        assert!(close(crate::chart::series_color(&ctx, &c, i), *w, 8), "monochrome2 series {i} uses the same spread");
    }
    let mut c = four_series(12);
    let red = Rgba::rgb(255, 0, 0);
    c.series[1].fill = Some(Fill::solid(ColorRef::rgb(red)));
    assert_eq!(crate::chart::series_fill(&ctx, &c, 1, c.series.get(1)), red, "the series' own fill wins");
}

#[test]
fn percent_stacked_series_labels_are_drawn_in_each_segment() {
    use crate::{RenderOpts, render_slide};
    use deckcraft_model::style::{ColorRef, Fill};
    use deckcraft_model::{Shape, ShapeId, ShapeKind, Xfrm};
    let yellow = Rgba::rgb(255, 255, 0);
    let cyan = Rgba::rgb(0, 255, 255);
    let draw = |labels: bool| {
        let mut c = Chart::sample(ChartType::PercentColumn);
        c.title = None;
        c.legend = None;
        c.categories = vec!["A".into()];
        c.series.truncate(2);
        for (s, (v, f)) in c.series.iter_mut().zip([(26.0, yellow), (74.0, cyan)]) {
            s.values = vec![Some(v)];
            s.fill = Some(Fill::solid(ColorRef::rgb(f)));
            s.data_labels = Some(labels);
        }
        let sh = Shape { id: ShapeId(7), xfrm: Some(Xfrm::new(0.0, 0.0, 960.0, 540.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
        let mut p = deck();
        std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
        render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() })
    };
    let (bare, labelled) = (draw(false), draw(true));
    let changed_on = |fill: Rgba| {
        (0..bare.width)
            .flat_map(|x| (0..bare.height).map(move |y| (x, y)))
            .filter(|(x, y)| {
                let b = bare.pixel(*x, *y);
                [b[0], b[1], b[2]] == [fill.r, fill.g, fill.b] && labelled.pixel(*x, *y) != b
            })
            .count()
    };
    assert!(changed_on(yellow) > 20, "the 26 label inside the lower segment");
    assert!(changed_on(cyan) > 20, "the 74 label inside the upper segment");
}
