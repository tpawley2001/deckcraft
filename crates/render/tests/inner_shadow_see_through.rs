//! `a:innerShdw` over a see-through fill: PowerPoint draws one shadow layer over the composited
//! fill at opacity `cA * a * B`, where `a` is the fill's alpha and `B` the Gaussian blur
//! (sigma = blurRad / 3) of the inverse coverage (1 outside the outline, `1 - a` inside).
//! Measured on PowerPoint's PDF export: edge .42 and plateau .227 for a = .651. An opaque fill
//! reduces to the plain edge ring.

use deckcraft_color::Rgba;
use deckcraft_model::style::{Fill, Line, Shadow};
use deckcraft_model::{ColorRef, Effects, Presentation, Shape, ShapeId, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};

/// Black inner shadow, blurRad 9 pt, no offset.
fn inner_shadow() -> Shadow {
    Shadow {
        color: ColorRef::rgb(Rgba::rgba(0, 0, 0, 255)),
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

/// A 300x200 pt rectangle at (100, 100) on a white slide, grey 200 fill at `alpha`, no outline,
/// rendered at 1 px per pt.
fn render(alpha: u8) -> deckcraft_render::Image {
    let mut p = Presentation::default();
    let sh = Shape {
        id: ShapeId(1),
        xfrm: Some(Xfrm::new(100.0, 100.0, 300.0, 200.0)),
        fill: Some(Fill::solid(ColorRef::rgb(Rgba::rgba(200, 200, 200, alpha)))),
        line: Some(Line { fill: Some(Fill::None), ..Default::default() }),
        effects: Some(Effects { inner_shadow: Some(inner_shadow()), ..Default::default() }),
        ..Default::default()
    };
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() })
}

/// Red channel at depth x (pt) inside the left edge, at mid height, vs the model (computed with
/// pixel centres x + 0.5, tolerance 8).
fn check(alpha: u8, want: &[(u32, f64)]) {
    let img = render(alpha);
    let mut bad = Vec::new();
    for &(x, w) in want {
        let got = f64::from(img.pixel(100 + x, 200)[0]);
        if (got - w).abs() > 8.0 {
            bad.push(format!("x={x}: got {got}, want {w}"));
        }
    }
    assert!(bad.is_empty(), "fill alpha {alpha}/255 with inner shadow: {}", bad.join("; "));
}

#[test]
fn see_through_fill_shadow_is_scaled_by_fill_alpha() {
    check(166, &[(0, 129.1), (1, 140.7), (3, 158.1), (6, 168.0), (9, 169.3), (20, 169.4), (150, 169.4)]);
}

#[test]
fn opaque_fill_keeps_todays_edge_ring() {
    check(255, &[(0, 113.2), (1, 138.3), (3, 175.7), (6, 197.0), (9, 199.8), (20, 200.0), (150, 200.0)]);
}
