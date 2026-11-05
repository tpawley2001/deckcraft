//! A two-colour gradient with a translucent stop blends linearly in sRGB (colour and alpha both
//! move with the position), unlike an opaque one, which follows PowerPoint's linear-light S-ramp.
//! Expected values measured from PowerPoint's export of a 45° gradient, 01C3CC to 7D2AE7 at 75 %
//! alpha, over white.

use super::{RenderOpts, render_slide};
use deckcraft_color::{ColorTransform, Rgba};
use deckcraft_model::style::{ColorRef, Fill, Gradient, GradientShape, GradientStop, Line};
use deckcraft_model::{Presentation, Shape, ShapeId, Xfrm};

fn square(end_alpha: Option<i32>) -> Presentation {
    let mut end = ColorRef::rgb(Rgba::rgb(0x7D, 0x2A, 0xE7));
    if let Some(a) = end_alpha {
        end.mods.push(ColorTransform::Alpha(a));
    }
    let sh = Shape {
        id: ShapeId(900),
        xfrm: Some(Xfrm::new(0.0, 0.0, 200.0, 200.0)),
        fill: Some(Fill::Gradient(Gradient {
            tile: [0.0; 4],
            // Listed as the file lists them: the 100 % stop first.
            stops: vec![GradientStop { pos: 1.0, color: end }, GradientStop { pos: 0.0, color: ColorRef::rgb(Rgba::rgb(0x01, 0xC3, 0xCC)) }],
            shape: GradientShape::Linear { angle: 45.0, scaled: true },
            rotate_with_shape: true,
            flip: None,
        })),
        line: Some(Line { fill: Some(Fill::None), ..Default::default() }),
        ..Default::default()
    };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

fn check(p: &Presentation, want: [((u32, u32), [i32; 3]); 3]) {
    let img = render_slide(p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    assert_eq!(&img.pixel(400, 400)[..3], &[255, 255, 255], "the slide behind is white");
    for ((x, y), w) in want {
        let px = img.pixel(x, y);
        let got = [px[0] as i32, px[1] as i32, px[2] as i32];
        assert!(got.iter().zip(w).all(|(g, w)| (g - w).abs() <= 4), "({x},{y}): {got:?} vs {w:?}");
    }
}

#[test]
fn a_translucent_stop_blends_linearly_in_srgb() {
    check(&square(Some(75_000)), [((40, 50), [42, 166, 213]), ((90, 90), [79, 140, 221]), ((150, 140), [121, 115, 229])]);
}

#[test]
fn opaque_stops_keep_the_linear_light_ramp() {
    check(&square(None), [((40, 50), [44, 184, 208]), ((90, 90), [83, 154, 216]), ((150, 140), [115, 94, 227])]);
}
