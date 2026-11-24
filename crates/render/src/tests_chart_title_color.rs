//! A chart title is drawn in its own text colour (`Chart::title_color`, read from the title's rich
//! text or `c:txPr`), not the chart's text colour; without one it keeps the chart's.
use crate::{RenderOpts, render_slide};
use deckcraft_color::Rgba;
use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, ColorRef, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use std::sync::Arc;

/// The darkest pixel (by its minimum channel) in the title band of a 600 x 400 chart at 80, 50.
fn darkest_title_pixel(c: Chart) -> [u8; 3] {
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes =
        vec![Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(80.0, 50.0, 600.0, 400.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() }];
    let img = render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    let mut best = [255u8; 3];
    for y in 50..110u32 {
        for x in 80..680u32 {
            let px = img.pixel(x, y);
            let px = [px[0], px[1], px[2]];
            let sum = |p: &[u8; 3]| p.iter().map(|v| u32::from(*v)).sum::<u32>();
            if sum(&px) < sum(&best) {
                best = px;
            }
        }
    }
    best
}

/// A titled chart with no series, no legend and no text colour: only the title is drawn.
fn titled(title_color: Option<ColorRef>, text_color: Option<ColorRef>) -> Chart {
    let mut c = Chart::sample(ChartType::Column);
    c.series.clear();
    c.legend = None;
    c.title = Some("Sales".into());
    c.implicit_format = true;
    c.text_color = text_color;
    c.title_color = title_color;
    c
}

#[test]
fn the_title_is_drawn_in_its_own_grey_not_black() {
    let grey = darkest_title_pixel(titled(Some(ColorRef::rgb(Rgba::rgb(0x59, 0x59, 0x59))), None));
    let plain = darkest_title_pixel(titled(None, None));
    // Without a colour of its own the title is as dark as before (the theme's text colour).
    assert!(plain.iter().all(|v| *v < 0x30), "an uncoloured title drew {plain:?}");
    // With one, its darkest ink is that grey: lighter than the plain title, not lighter than the grey.
    assert!(grey.iter().all(|v| *v > plain[0].saturating_add(0x20) && *v <= 0x70), "a grey title drew {grey:?}");
}

#[test]
fn the_title_colour_wins_over_the_chart_text_colour() {
    let red = ColorRef::rgb(Rgba::rgb(0xC0, 0, 0));
    let blue = ColorRef::rgb(Rgba::rgb(0, 0, 0xC0));
    let px = darkest_title_pixel(titled(Some(blue.clone()), Some(red.clone())));
    assert!(px[2] > px[0].saturating_add(0x60), "the title took the chart's text colour: {px:?}");
    let px = darkest_title_pixel(titled(None, Some(red)));
    assert!(px[0] > px[2].saturating_add(0x60), "an uncoloured title must keep the chart's text colour: {px:?}");
}
