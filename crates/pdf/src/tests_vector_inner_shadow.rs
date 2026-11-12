//! Vector PDF export of shapes with an inner shadow: as in PowerPoint's own PDF, the shape's fill is a
//! vector path, the inner shadow alone is a local picture placed over it, and the outline is a vector
//! stroke drawn after the picture.

use std::sync::Arc;

use super::*;
use deckcraft_color::Rgba;
use deckcraft_model::style::{ColorRef, Effects, Fill as ShapeFill, Line, Shadow};
use deckcraft_model::{Shape, ShapeId, Xfrm};

fn one_slide() -> Presentation {
    let mut p = deckcraft_model::defaults::new_presentation(None);
    Arc::make_mut(&mut p.slides[0]).shapes.clear();
    p
}

fn opts() -> PdfOptions {
    PdfOptions { layout: PageLayout::Slides, dpi: 72.0, ..Default::default() }
}

fn shadow(inner: bool) -> Shadow {
    Shadow {
        color: ColorRef::rgb(Rgba::BLACK),
        blur: 9.0,
        dist: if inner { 0.0 } else { 6.0 },
        dir: 45.0,
        inner,
        sx: 1.0,
        sy: 1.0,
        kx: 0.0,
        ky: 0.0,
        align: String::new(),
        rotate_with_shape: false,
    }
}

fn shape(effects: Option<Effects>, fill: Rgba) -> Shape {
    let mut s = Shape {
        id: ShapeId(901),
        xfrm: Some(Xfrm::new(100.0, 300.0, 200.0, 100.0)),
        fill: Some(ShapeFill::solid(ColorRef::rgb(fill))),
        ..Default::default()
    };
    s.line = Some(Line { width: Some(2.0), fill: Some(ShapeFill::solid(ColorRef::rgb(Rgba::rgb(0x20, 0x20, 0x80)))), ..Default::default() });
    s.effects = effects;
    s
}

fn opaque() -> Rgba {
    Rgba::rgb(0xF0, 0x80, 0x20)
}

fn pdf_of(s: Option<Shape>) -> Vec<u8> {
    let mut p = one_slide();
    if let Some(s) = s {
        Arc::make_mut(&mut p.slides[0]).shapes.push(s);
    }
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

fn inner() -> Effects {
    Effects { inner_shadow: Some(shadow(true)), ..Default::default() }
}

#[test]
fn inner_shadow_keeps_vector_fill_and_outline() {
    let plain = pdf_of(Some(shape(None, opaque())));
    let shadowed = pdf_of(Some(shape(Some(inner()), opaque())));
    let (f0, s0) = paints(&plain);
    let (f1, s1) = paints(&shadowed);
    assert!(f0 >= 1 && s0 >= 1, "the plain shape is a filled and stroked path ({f0}, {s0})");
    assert!(f1 >= f0, "inner shadow: the fill is still a vector path ({f1} fills vs {f0})");
    assert!(s1 >= s0, "inner shadow: the outline is still a vector stroke ({s1} strokes vs {s0})");
    let n = image_count(&shadowed);
    assert!((1..=2).contains(&n), "one local inner-shadow picture (and its mask), got {n} images");
}

#[test]
fn inner_shadow_picture_sits_between_fill_and_outline() {
    // PowerPoint's order: fill path, then the shadow picture, then the outline stroke.
    let empty_fills = paints(&pdf_of(None)).0;
    let pdf = pdf_of(Some(shape(Some(inner()), opaque())));
    let do_at = pdf.windows(4).position(|w| w == b" Do\n").expect("the inner shadow picture is placed");
    let (before, after) = pdf.split_at(do_at);
    assert!(paints(before).0 > empty_fills, "the shape's fill is painted before (under) the inner shadow picture");
    assert!(paints(after).1 >= 1, "the outline is stroked after (over) the inner shadow picture");
}

#[test]
fn see_through_fill_with_inner_shadow_stays_vector() {
    let fill = Rgba { a: 166, ..opaque() };
    let plain = pdf_of(Some(shape(None, fill)));
    let shadowed = pdf_of(Some(shape(Some(inner()), fill)));
    let (f0, s0) = paints(&plain);
    let (f1, s1) = paints(&shadowed);
    assert!(f1 >= f0 && s1 >= s0, "65% fill + inner shadow: fill/outline vector ({f1}/{s1} vs {f0}/{s0})");
    let n = image_count(&shadowed);
    assert!((1..=2).contains(&n), "one local inner-shadow picture (and its mask), got {n} images");
}

#[test]
fn outer_and_inner_shadow_together_stay_vector() {
    let both = Effects { outer_shadow: Some(shadow(false)), inner_shadow: Some(shadow(true)), ..Default::default() };
    let plain = pdf_of(Some(shape(None, opaque())));
    let pdf = pdf_of(Some(shape(Some(both), opaque())));
    let (f0, s0) = paints(&plain);
    let (f1, s1) = paints(&pdf);
    assert!(f1 >= f0 && s1 >= s0, "outer + inner shadow: fill/outline vector ({f1}/{s1} vs {f0}/{s0})");
    let n = image_count(&pdf);
    assert!((2..=4).contains(&n), "two local pictures (behind and over), with masks, got {n} images");
}

#[test]
fn soft_edge_with_inner_shadow_stays_one_picture() {
    // Guard: soft edges still rasterize the whole shape art (no vector fill/stroke of the shape).
    let fx = Effects { inner_shadow: Some(shadow(true)), soft_edge: Some(5.0), ..Default::default() };
    let (fe, se) = paints(&pdf_of(None));
    let pdf = pdf_of(Some(shape(Some(fx), opaque())));
    let (f1, s1) = paints(&pdf);
    assert_eq!((f1, s1), (fe, se), "soft edge: the shape art stays a picture");
    assert!(image_count(&pdf) >= 1);
}
