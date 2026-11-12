//! `a:innerShdw` on a shape with no fill: PowerPoint draws no inner shadow at all (its PDF export
//! shows the slide background right up to the shape's edges). A filled shape keeps its shadow.

use deckcraft_color::Rgba;
use deckcraft_model::style::{Fill, Line, Shadow};
use deckcraft_model::{ColorRef, Effects, Presentation, Shape, ShapeId, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};

/// `<a:innerShdw blurRad="63500" dist="50800" dir="18900000">` black at 50% alpha.
fn inner_shadow(blur: f64, dist: f64, dir: f64, alpha: u8) -> Shadow {
    Shadow {
        color: ColorRef::rgb(Rgba::rgba(0, 0, 0, alpha)),
        blur,
        dist,
        dir,
        inner: true,
        sx: 1.0,
        sy: 1.0,
        kx: 0.0,
        ky: 0.0,
        align: "b".into(),
        rotate_with_shape: true,
    }
}

/// A 300x200 pt rectangle at (100, 100) on a white slide, no outline, rendered at 1 px per pt.
fn render(fill: Fill, shadow: Shadow) -> deckcraft_render::Image {
    let mut p = Presentation::default();
    let sh = Shape {
        id: ShapeId(1),
        xfrm: Some(Xfrm::new(100.0, 100.0, 300.0, 200.0)),
        fill: Some(fill),
        line: Some(Line { fill: Some(Fill::None), ..Default::default() }),
        effects: Some(Effects { inner_shadow: Some(shadow), ..Default::default() }),
        ..Default::default()
    };
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() })
}

#[test]
fn no_fill_shape_draws_no_inner_shadow() {
    for sh in [inner_shadow(5.0, 4.0, 315.0, 128), inner_shadow(9.0, 0.0, 0.0, 255)] {
        let img = render(Fill::None, sh.clone());
        // 1 pt and 3 pt inside each edge, at the middle of that edge.
        let probes = [(101, 200), (103, 200), (398, 200), (396, 200), (250, 101), (250, 103), (250, 298), (250, 296)];
        for (x, y) in probes {
            let px = img.pixel(x, y);
            assert!(
                px[0] >= 250 && px[1] >= 250 && px[2] >= 250,
                "no-fill shape with inner shadow (blur {}, dist {}, dir {}): pixel ({x},{y}) = {px:?}, want white",
                sh.blur,
                sh.dist,
                sh.dir
            );
        }
    }
}

#[test]
fn opaque_fill_keeps_its_inner_shadow_edges() {
    let img = render(Fill::solid(ColorRef::rgb(Rgba::rgb(128, 128, 128))), inner_shadow(9.0, 0.0, 0.0, 255));
    let edge = img.pixel(101, 200)[0];
    let centre = img.pixel(250, 200)[0];
    assert!(i32::from(edge) + 10 < i32::from(centre), "opaque fill: edge {edge} should be darker than centre {centre}");
}
