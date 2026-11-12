//! `a:innerShdw` takes its mask from the fill's alpha: a see-through fill gets the shadow colour
//! across its whole interior, as PowerPoint draws it: `a * (1 - a)` of it over the composited fill
//! (see `inner_shadow_see_through.rs` for the measured model).

use deckcraft_color::Rgba;
use deckcraft_model::style::{Fill, Line, Shadow};
use deckcraft_model::{ColorRef, Effects, Presentation, Shape, ShapeId, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};

fn inner_shadow() -> Shadow {
    Shadow {
        color: ColorRef::rgb(Rgba::rgb(0, 0, 0)),
        blur: 9.0,
        dist: 0.0,
        dir: 0.0,
        inner: true,
        sx: 1.0,
        sy: 1.0,
        kx: 0.0,
        ky: 0.0,
        align: "b".into(),
        rotate_with_shape: true,
    }
}

/// Centre pixel (red channel) of a 300x200 pt grey rectangle with fill alpha `alpha` on a white slide.
fn centre(alpha: u8, shadow: bool) -> u8 {
    let mut p = Presentation::default();
    let mut sh = Shape {
        id: ShapeId(1),
        xfrm: Some(Xfrm::new(100.0, 100.0, 300.0, 200.0)),
        fill: Some(Fill::solid(ColorRef::rgb(Rgba::rgba(128, 128, 128, alpha)))),
        line: Some(Line { fill: Some(Fill::None), ..Default::default() }),
        ..Default::default()
    };
    if shadow {
        sh.effects = Some(Effects { inner_shadow: Some(inner_shadow()), ..Default::default() });
    }
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    let img = render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    img.pixel(250, 200)[0]
}

fn assert_near(got: u8, want: u8, what: &str) {
    assert!((i32::from(got) - i32::from(want)).abs() <= 4, "{what}: got {got}, want {want}");
}

#[test]
fn see_through_fill_without_inner_shadow() {
    assert_near(centre(166, false), 172, "65% grey over white, no shadow");
}

#[test]
fn opaque_fill_keeps_a_clear_interior() {
    assert_near(centre(255, true), 128, "opaque fill: inner shadow only along the edges");
}

#[test]
fn see_through_fill_gets_the_shadow_across_its_interior() {
    // 65% grey 128 over white is 172; the plateau shadow is a * (1 - a) = .227 of black: 133.
    assert_near(centre(166, true), 133, "65% fill: 22.7% of the shadow colour over the whole interior");
}
