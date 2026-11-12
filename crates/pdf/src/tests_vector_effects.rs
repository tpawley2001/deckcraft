//! Vector PDF export of shapes with blur-based effects (outer shadow, glow): the shape's own
//! fill, outline and text stay vector paths and text; only the blurred effect is a local
//! picture, drawn behind the shape.

use std::sync::Arc;

use super::*;
use deckcraft_color::Rgba;
use deckcraft_model::style::{ColorRef, Effects, Fill as ShapeFill, Glow, Line, Shadow};
use deckcraft_model::text::TextBody;
use deckcraft_model::{Shape, ShapeId, Xfrm};

fn one_slide() -> Presentation {
    let mut p = deckcraft_model::defaults::new_presentation(None);
    Arc::make_mut(&mut p.slides[0]).shapes.clear();
    p
}

fn opts() -> PdfOptions {
    PdfOptions { layout: PageLayout::Slides, dpi: 72.0, ..Default::default() }
}

fn shadow() -> Shadow {
    Shadow {
        color: ColorRef::rgb(Rgba::BLACK),
        blur: 8.0,
        dist: 6.0,
        dir: 45.0,
        inner: false,
        sx: 1.0,
        sy: 1.0,
        kx: 0.0,
        ky: 0.0,
        align: String::new(),
        rotate_with_shape: false,
    }
}

fn shape(effects: Option<Effects>, text: bool) -> Shape {
    let mut s = Shape {
        id: ShapeId(900),
        xfrm: Some(Xfrm::new(100.0, 300.0, 200.0, 100.0)),
        fill: Some(ShapeFill::solid(ColorRef::rgb(Rgba::rgb(0xF0, 0x80, 0x20)))),
        ..Default::default()
    };
    s.line = Some(Line { width: Some(2.0), fill: Some(ShapeFill::solid(ColorRef::rgb(Rgba::rgb(0x20, 0x20, 0x80)))), ..Default::default() });
    s.effects = effects;
    if text {
        s.text = Some(TextBody::from_text("Shadowed"));
    }
    s
}

fn pdf_of(s: Shape) -> Vec<u8> {
    let mut p = one_slide();
    Arc::make_mut(&mut p.slides[0]).shapes.push(s);
    export_with(&p, &opts(), false).expect("export")
}

fn count(hay: &[u8], needle: &[u8]) -> usize {
    hay.windows(needle.len()).filter(|w| *w == needle).count()
}

/// Path fill and stroke painting operators in the (uncompressed) page content.
fn paints(pdf: &[u8]) -> (usize, usize) {
    let fills = count(pdf, b"\nf\n") + count(pdf, b" f\n") + count(pdf, b"\nf*\n") + count(pdf, b" f*\n");
    let strokes = count(pdf, b"\nS\n") + count(pdf, b" S\n");
    (fills, strokes)
}

fn image_count(pdf: &[u8]) -> usize {
    count(pdf, b"/Subtype/Image")
}

#[test]
fn shadowed_shape_keeps_vector_fill_and_outline() {
    let plain = pdf_of(shape(None, false));
    let shadowed = pdf_of(shape(Some(Effects { outer_shadow: Some(shadow()), ..Default::default() }), false));
    let (f0, s0) = paints(&plain);
    let (f1, s1) = paints(&shadowed);
    assert!(f0 >= 1 && s0 >= 1, "the plain shape is a filled and stroked path ({f0}, {s0})");
    assert!(f1 >= f0, "the shadowed shape's fill is still a vector path: {f1} fills vs {f0} without the shadow");
    assert!(s1 >= s0, "the shadowed shape's outline is still a vector stroke: {s1} strokes vs {s0} without the shadow");
    // The blurred shadow itself is a picture (and its soft mask): at most two image XObjects.
    let n = image_count(&shadowed);
    assert!((1..=2).contains(&n), "one local shadow raster, got {n} images");
}

#[test]
fn glowing_shape_keeps_vector_fill_and_outline() {
    let plain = pdf_of(shape(None, false));
    let glow = Glow { color: ColorRef::rgb(Rgba::rgb(0xFF, 0xD0, 0x00)), radius: 10.0 };
    let glowing = pdf_of(shape(Some(Effects { glow: Some(glow), ..Default::default() }), false));
    let (f0, s0) = paints(&plain);
    let (f1, s1) = paints(&glowing);
    assert!(f1 >= f0 && s1 >= s0, "glow: fill/outline must stay vector ({f1}/{s1} vs {f0}/{s0})");
    let n = image_count(&glowing);
    assert!((1..=2).contains(&n), "one local glow raster, got {n} images");
}

#[test]
fn shadow_picture_is_painted_before_the_shape() {
    // PowerPoint draws the shadow behind the shape: the image is placed (`Do`) before the
    // shape's fill colour is painted.
    let pdf = pdf_of(shape(Some(Effects { outer_shadow: Some(shadow()), ..Default::default() }), true));
    let do_at = pdf.windows(4).position(|w| w == b" Do\n").expect("the shadow picture is placed");
    let after = &pdf[do_at..];
    assert!(paints(after).0 >= 1, "the shape's fill is painted after (over) the shadow picture");
    // The text stays text.
    assert!(count(&pdf, format!("<{:04X}>", 'S' as u32).as_bytes()) > 0);
}
