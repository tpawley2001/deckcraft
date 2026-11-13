//! Vector PDF export of pattern fills (`a:pattFill`, ECMA-376 Part 1 §20.1.8.47) whose two colours
//! are the same: one plain colour, written as a solid fill rather than a tiling pattern (ISO 32000-1
//! §8.7.3), whose cell seams PDF viewers draw as a grid.

use std::sync::Arc;

use super::*;
use deckcraft_color::Rgba;
use deckcraft_model::style::{ColorRef, Fill as ShapeFill, PatternFill};
use deckcraft_model::{Shape, ShapeId, Xfrm};

fn pdf_of(preset: &str, fg: Rgba, bg: Rgba) -> Vec<u8> {
    let mut p = deckcraft_model::defaults::new_presentation(None);
    let s = Arc::make_mut(&mut p.slides[0]);
    s.shapes.clear();
    let fill = ShapeFill::Pattern(PatternFill { preset: preset.into(), fg: ColorRef::rgb(fg), bg: ColorRef::rgb(bg) });
    s.shapes.push(Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(100.0, 100.0, 300.0, 200.0)), fill: Some(fill), ..Default::default() });
    let o = PdfOptions { layout: PageLayout::Slides, dpi: 72.0, ..Default::default() };
    export_with(&p, &o, false).expect("export")
}

fn count(hay: &[u8], needle: &[u8]) -> usize {
    hay.windows(needle.len()).filter(|w| *w == needle).count()
}

#[test]
fn white_on_white_pattern_is_a_solid_fill() {
    let pdf = pdf_of("pct70", Rgba::rgb(0xFF, 0xFF, 0xFF), Rgba::rgb(0xFF, 0xFF, 0xFF));
    assert_eq!(count(&pdf, b"/PatternType 1"), 0, "same-colour pattern written as a tiling pattern");
}

#[test]
fn same_colour_pattern_is_a_solid_fill() {
    let pdf = pdf_of("pct70", Rgba::rgb(0x33, 0x66, 0xCC), Rgba::rgb(0x33, 0x66, 0xCC));
    assert_eq!(count(&pdf, b"/PatternType 1"), 0, "same-colour pattern written as a tiling pattern");
}

#[test]
fn two_colour_pattern_stays_a_tiling_pattern() {
    let pdf = pdf_of("pct70", Rgba::rgb(0xFC, 0x01, 0x28), Rgba::rgb(0xFF, 0xFF, 0xFF));
    assert!(count(&pdf, b"/PatternType 1") > 0, "a two-colour pattern is a tiling pattern");
}
