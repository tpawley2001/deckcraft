//! A text box's `TextRulerAtom` (0x0FA6, [MS-PPT] 2.9.39) stores each level's `leftMargin` and
//! `indent` as signed 16-bit master units (576 per inch, 8 per point). Real decks store negative
//! values there; PowerPoint draws the first line at text position 0 (measured on its PDF of a
//! real deck with `indent1 = -144`: the first line starts where the wrapped lines do), not at a
//! huge unsigned indent.
#![allow(clippy::unwrap_used)]

use super::{MASTER_ID, anchor, drawing, fsp, slide_atom, streams_with_slide, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};

/// A `TextRulerAtom` setting only level 1's left margin and/or indent.
fn ruler(margin1: Option<i16>, indent1: Option<i16>) -> Vec<u8> {
    let mut mask = 0u32;
    let mut body = vec![];
    if let Some(m) = margin1 {
        mask |= 1 << 3;
        body.extend_from_slice(&m.to_le_bytes());
    }
    if let Some(i) = indent1 {
        mask |= 1 << 8;
        body.extend_from_slice(&i.to_le_bytes());
    }
    atom(rt::TEXT_RULER, 0, &[&mask.to_le_bytes()[..], &body].concat())
}

/// (left margin, indent) in points of each paragraph of a one-shape slide whose text box (text
/// type Other) holds `extra`.
fn import(extra: Vec<Vec<u8>>) -> Vec<(f64, f64)> {
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), anchor(100, 100, 400, 400), text_box(4, "1) First\r2) Second", &extra)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    let p = crate::import(&bytes).unwrap();
    let tb = p.slides[0].shapes.iter().find_map(|s| s.text.as_ref()).unwrap();
    tb.paragraphs.iter().map(|para| (para.props.margin_left.unwrap_or(0.0), para.props.indent.unwrap_or(0.0))).collect()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn a_negative_ruler_indent_puts_the_first_line_at_the_text_position() {
    // indent1 = -144 (0xFF70, -18 pt): first line at 0, like the wrapped lines.
    for (margin, indent) in import(vec![ruler(None, Some(-144))]) {
        assert!(close(margin, 0.0), "margin {margin}");
        assert!(close(margin + indent, 0.0), "first line at {} (indent {indent})", margin + indent);
    }
}

#[test]
fn a_negative_ruler_margin_puts_the_text_at_zero() {
    // leftMargin1 = -144, indent1 = 0: "unverified: most likely" text at 0, never thousands of points.
    for (margin, indent) in import(vec![ruler(Some(-144), Some(0))]) {
        assert!(close(margin, 0.0), "margin {margin}");
        assert!(close(margin + indent, 0.0), "first line at {}", margin + indent);
    }
}

/// Guard: positive values keep their meaning (text at 36 pt, bullet/first line at 18 pt).
#[test]
fn positive_ruler_values_are_unchanged() {
    for (margin, indent) in import(vec![ruler(Some(288), Some(144))]) {
        assert!(close(margin, 36.0), "margin {margin}");
        assert!(close(indent, -18.0), "indent {indent}");
    }
}

/// A `StyleTextPropAtom` whose one paragraph run (all text) has a TextPFException with
/// leftMargin (bit 8) = 0 and indent (bit 10) = -144.
fn style_with_negative_indent() -> Vec<u8> {
    let mut style = vec![];
    style.extend_from_slice(&19u32.to_le_bytes()); // "1) First\r2) Second" + final mark
    style.extend_from_slice(&0u16.to_le_bytes()); // indent level
    style.extend_from_slice(&((1u32 << 8) | (1 << 10)).to_le_bytes());
    style.extend_from_slice(&0i16.to_le_bytes());
    style.extend_from_slice(&(-144i16).to_le_bytes());
    style.extend_from_slice(&19u32.to_le_bytes()); // one character run, no properties
    style.extend_from_slice(&0u32.to_le_bytes());
    atom(rt::STYLE_TEXT_PROP, 0, &style)
}

#[test]
fn a_negative_paragraph_exception_indent_puts_the_first_line_at_the_text_position() {
    let paras = import(vec![style_with_negative_indent()]);
    assert_eq!(paras.len(), 2);
    for (margin, indent) in paras {
        assert!(close(margin, 0.0), "margin {margin}");
        assert!(close(margin + indent, 0.0), "first line at {} (indent {indent})", margin + indent);
    }
}
