//! Chart styles 17-24 cast the theme's third effect-style outer shadow under bars and bubbles
//! (ECMA-376 Part 1 §20.1.4.1.12), drawn through a blur filter. A slide with such a chart must be
//! rendered on a single-threaded canvas: a multi-threaded one cannot run filters, and the slide
//! came out blank.

use std::sync::Arc;

use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{RenderOpts, needs_filters, panics_caught, render_slide};

fn chart_shape(style: u32) -> Shape {
    let mut c = Chart::sample(ChartType::Column);
    c.style = style;
    c.title = None;
    c.legend = None;
    Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(100.0, 100.0, 500.0, 300.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() }
}

fn deck(style: u32) -> Presentation {
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes = vec![chart_shape(style)];
    p
}

fn without_theme_shadow(mut p: Presentation) -> Presentation {
    let m = Arc::make_mut(&mut p.masters[0]);
    for e in &mut m.theme.format.effects {
        e.outer_shadow = None;
    }
    p
}

/// Non-white pixels inside the chart frame (100..600 x 100..400 pt at scale 1).
fn inked(p: &Presentation, threads: u16) -> usize {
    let img = render_slide(p, 0, &RenderOpts { scale: 1.0, threads, ..Default::default() });
    let mut n = 0;
    for y in 110..390 {
        for x in 110..590 {
            let px = img.pixel(x, y);
            if px[0] < 200 || px[1] < 200 || px[2] < 200 {
                n += 1;
            }
        }
    }
    n
}

fn assert_renders_threaded(p: &Presentation) {
    let before = panics_caught();
    let single = inked(p, 0);
    let multi = inked(p, 4);
    assert_eq!(panics_caught(), before, "rendering the chart slide panicked");
    assert!(single > 2000, "single-threaded render drew no bars ({single} px)");
    assert!(multi > 2000, "multi-threaded render drew no bars ({multi} px): the slide came out blank");
}

#[test]
fn style_shadow_chart_needs_filters() {
    let p = deck(18);
    assert!(needs_filters(&p, &p.slides[0]), "a style-18 chart over a theme outer shadow blurs");
    for style in [17, 20, 24] {
        let p = deck(style);
        assert!(needs_filters(&p, &p.slides[0]), "style {style}");
    }
    let p = deck(2);
    assert!(!needs_filters(&p, &p.slides[0]), "style 2 casts no style shadow");
    let p = without_theme_shadow(deck(18));
    assert!(!needs_filters(&p, &p.slides[0]), "no theme shadow, nothing to blur");
}

#[test]
fn style_shadow_chart_renders_multi_threaded() {
    assert_renders_threaded(&deck(18));
    assert_renders_threaded(&deck(2));
}

#[test]
fn grouped_chart_renders_multi_threaded() {
    let mut p = Presentation::default();
    let g = Shape {
        id: ShapeId(800),
        xfrm: Some(Xfrm::new(100.0, 100.0, 500.0, 300.0)),
        kind: ShapeKind::Group { children: vec![chart_shape(18)], child: Xfrm::new(100.0, 100.0, 500.0, 300.0) },
        ..Default::default()
    };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![g];
    assert!(needs_filters(&p, &p.slides[0]), "a grouped style-18 chart blurs");
    assert_renders_threaded(&p);
}

#[test]
fn layout_chart_renders_multi_threaded() {
    let mut p = Presentation::default();
    let lid = p.slides[0].layout;
    Arc::make_mut(&mut p.slides[0]).shapes.clear();
    {
        let m = Arc::make_mut(&mut p.masters[0]);
        let l = m.layouts.iter_mut().find(|l| l.id == lid).expect("the slide's layout");
        l.shapes.push(chart_shape(18));
    }
    assert!(needs_filters(&p, &p.slides[0]), "a style-18 chart on the layout blurs");
    assert_renders_threaded(&p);
}
