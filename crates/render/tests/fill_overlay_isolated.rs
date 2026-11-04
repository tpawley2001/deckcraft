//! `a:fillOverlay` blends with the shape's own fill (ECMA-376 Part 1, 20.1.8.29), not with the
//! slide and shapes behind a partly transparent fill, and PowerPoint draws the blended result
//! opaque: a "Flow"-style band (a tiled picture at `alphaModFix` 50% under a `mult` gradient) shows
//! none of the photo behind it.

use deckcraft_color::Rgba;
use deckcraft_model::style::{Fill, FillOverlay, Line};
use deckcraft_model::{ColorRef, Effects, Presentation, Shape, ShapeId, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};

fn rect(id: u32, xfrm: Xfrm, fill: Rgba) -> Shape {
    Shape {
        id: ShapeId(id),
        xfrm: Some(xfrm),
        fill: Some(Fill::solid(ColorRef::rgb(fill))),
        line: Some(Line { fill: Some(Fill::None), ..Default::default() }),
        ..Default::default()
    }
}

/// Centre pixel of a half-transparent white shape (with `overlay`) over an opaque blue rectangle,
/// and a pixel on the blue rectangle outside the shape.
fn draw(overlay: Option<(&str, Rgba)>) -> ([u8; 3], [u8; 3]) {
    let mut p = Presentation::default();
    let blue = rect(1, Xfrm::new(50.0, 50.0, 400.0, 250.0), Rgba::rgb(0, 0, 255));
    let mut top = rect(2, Xfrm::new(100.0, 100.0, 200.0, 100.0), Rgba::rgba(255, 255, 255, 128));
    if let Some((blend, c)) = overlay {
        top.effects =
            Some(Effects { fill_overlay: Some(FillOverlay { blend: blend.into(), fill: Fill::solid(ColorRef::rgb(c)) }), ..Default::default() });
    }
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![blue, top];
    let img = render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    let rgb = |x: u32, y: u32| {
        let px = img.pixel(x, y);
        [px[0], px[1], px[2]]
    };
    (rgb(200, 150), rgb(400, 250))
}

fn assert_near(got: [u8; 3], want: [u8; 3], what: &str) {
    assert!(got.iter().zip(want).all(|(&g, w)| (i32::from(g) - i32::from(w)).abs() <= 4), "{what}: got {got:?}, want {want:?}");
}

#[test]
fn no_overlay_shows_the_backdrop_through_the_fill() {
    let (centre, outside) = draw(None);
    assert_near(centre, [128, 128, 255], "plain half-transparent white over blue");
    assert_near(outside, [0, 0, 255], "blue rectangle outside the shape");
}

#[test]
fn multiply_overlay_does_not_darken_the_backdrop() {
    let (centre, outside) = draw(Some(("mult", Rgba::rgb(255, 0, 0))));
    assert_near(centre, [255, 0, 0], "mult red over half-transparent white (white over white), drawn opaque");
    assert_near(outside, [0, 0, 255], "blue rectangle outside the shape");
}

#[test]
fn normal_overlay_is_drawn_opaque() {
    let (centre, _) = draw(Some(("over", Rgba::rgb(128, 128, 128))));
    assert_near(centre, [128, 128, 128], "grey overlay over a half-transparent fill, drawn opaque");
}

#[test]
fn screen_overlay_blends_with_the_fill_not_the_backdrop() {
    let (centre, _) = draw(Some(("screen", Rgba::rgb(255, 0, 0))));
    assert_near(centre, [255, 255, 255], "screen red over white is white, drawn opaque");
}

#[test]
fn overlay_result_is_the_same_over_any_backdrop() {
    // Half-transparent white with a `mult` 50% grey overlay, over a black slide and over a white
    // slide: the blue band of a real deck shows no trace of the photo behind it in PowerPoint.
    let centre = |bg: Rgba| {
        let mut p = Presentation::default();
        let mut top = rect(2, Xfrm::new(100.0, 100.0, 200.0, 100.0), Rgba::rgba(255, 255, 255, 128));
        top.effects = Some(Effects {
            fill_overlay: Some(FillOverlay { blend: "mult".into(), fill: Fill::solid(ColorRef::rgb(Rgba::rgb(128, 128, 128))) }),
            ..Default::default()
        });
        let slide = std::sync::Arc::make_mut(&mut p.slides[0]);
        slide.background = Some(deckcraft_model::Background::fill(Fill::solid(ColorRef::rgb(bg))));
        slide.shapes = vec![top];
        let img = render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
        let px = img.pixel(200, 150);
        [px[0], px[1], px[2]]
    };
    assert_near(centre(Rgba::rgb(0, 0, 0)), [128, 128, 128], "over a black slide");
    assert_near(centre(Rgba::rgb(255, 255, 255)), [128, 128, 128], "over a white slide");
}
