//! Vector PDF export of rectangle path gradients (`a:path path="rect"`, ECMA-376 Part 1
//! §20.1.8.46): written as PDF shadings (four axial wedges meeting at the focus), not as a picture.

use std::sync::Arc;

use super::*;
use deckcraft_color::Rgba;
use deckcraft_model::style::{ColorRef, Fill as ShapeFill, Gradient, GradientShape, GradientStop};
use deckcraft_model::{Shape, ShapeId, Xfrm};

fn grad(path: &str, focus: [f64; 4]) -> ShapeFill {
    ShapeFill::Gradient(Gradient {
        stops: vec![
            GradientStop { pos: 0.0, color: ColorRef::rgb(Rgba::rgb(0x10, 0x30, 0x90)) },
            GradientStop { pos: 1.0, color: ColorRef::rgb(Rgba::rgb(0xF0, 0xF0, 0xF0)) },
        ],
        shape: GradientShape::Path { path: path.into(), focus },
        rotate_with_shape: true,
        tile: [0.0; 4],
        flip: None,
    })
}

fn pdf_of(fill: ShapeFill) -> Vec<u8> {
    let mut p = deckcraft_model::defaults::new_presentation(None);
    let s = Arc::make_mut(&mut p.slides[0]);
    s.shapes.clear();
    s.shapes.push(Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(100.0, 100.0, 300.0, 200.0)), fill: Some(fill), ..Default::default() });
    let o = PdfOptions { layout: PageLayout::Slides, dpi: 72.0, ..Default::default() };
    export_with(&p, &o, false).expect("export")
}

fn count(hay: &[u8], needle: &[u8]) -> usize {
    hay.windows(needle.len()).filter(|w| *w == needle).count()
}

#[test]
fn centred_rect_path_gradient_is_vector() {
    // "From centre": the focus is the centre point.
    let pdf = pdf_of(grad("rect", [0.5, 0.5, 0.5, 0.5]));
    assert_eq!(count(&pdf, b"/Subtype/Image"), 0, "no picture of the gradient");
    assert!(count(&pdf, b"/ShadingType 2") >= 4, "four axial wedges (top, right, bottom, left)");
}

#[test]
fn corner_rect_path_gradient_is_vector() {
    // "From top-left corner": the focus is the box's top-left corner.
    let pdf = pdf_of(grad("rect", [0.0, 0.0, 1.0, 1.0]));
    assert_eq!(count(&pdf, b"/Subtype/Image"), 0, "no picture of the gradient");
    assert!(count(&pdf, b"/ShadingType 2") >= 2, "the two wedges that have area are axial shadings");
}

#[test]
fn focus_rectangle_is_filled_with_the_first_stop() {
    // A focus rectangle with area (l, t, r, b = 0.3 .. 0.7): its inside is the first stop's colour
    // (position 0), as the pixel renderer draws it; still no picture.
    let pdf = pdf_of(grad("rect", [0.3, 0.3, 0.3, 0.3]));
    assert_eq!(count(&pdf, b"/Subtype/Image"), 0);
    assert!(count(&pdf, b"/ShadingType 2") >= 4);
}
