//! Bulleted text in a two-column slide's half-body placeholders keeps its hanging indent: the
//! bullet sits at the level's indent and the text (and its wrapped lines) at the level's left
//! margin, as PowerPoint draws it.
//!
//! Cause: the half-body text type (HalfBody 7, [MS-PPT] TextTypeEnum) has its own
//! `TextMasterStyleAtom` ([MS-PPT] 2.9.35) that inherits from the body's. A real deck's half-body
//! style sets only `leftMargin = 0` on its first level and nothing on the others, and its shapes
//! carry no `TextRulerAtom`. The style sheet applied all of the body's levels 0..=N and then all
//! of the half-body's levels 0..=N, so the half-body's level-1 `leftMargin = 0` overwrote the
//! body's level-2 left margin while the body's level-2 indent survived: `marL = 0` with a positive
//! first-line `indent`. The bullet stayed in place but the bullet gap was lost and wrapped lines
//! went back to the box's left edge. Levels now cascade level by level, the body's level before
//! the half-body's, so a half-body level that sets nothing keeps the body's value for that level.
//!
//! Master units: 576 per inch, so 8 per point.
#![allow(clippy::unwrap_used)]

use super::{MASTER_ID, anchor, drawing, fsp, placeholder, slide_atom, streams_with_master, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};

/// A TextPFException ([MS-PPT] 2.9.18) with, when given, bullet on/off and character, left
/// margin and indent.
fn pf(bullet: Option<(bool, u16)>, margin: Option<u16>, indent: Option<u16>) -> Vec<u8> {
    let mut mask = 0u32;
    let mut body = vec![];
    if let Some((on, ch)) = bullet {
        mask |= 1 | (1 << 7); // hasBullet, bulletChar
        body.extend_from_slice(&u16::from(on).to_le_bytes());
        body.extend_from_slice(&ch.to_le_bytes());
    }
    if let Some(m) = margin {
        mask |= 1 << 8;
        body.extend_from_slice(&m.to_le_bytes());
    }
    if let Some(i) = indent {
        mask |= 1 << 10;
        body.extend_from_slice(&i.to_le_bytes());
    }
    [&mask.to_le_bytes()[..], &body].concat()
}

/// An empty TextCFException.
fn cf() -> Vec<u8> {
    0u32.to_le_bytes().to_vec()
}

/// The body style: level 1 no bullet, text at 27 pt (216); level 2 en-dash bullet at 36 pt (288),
/// text at 58.5 pt (468).
fn body_style() -> Vec<u8> {
    let mut b = 2u16.to_le_bytes().to_vec();
    b.extend(pf(Some((false, 0x2022)), Some(216), Some(0)));
    b.extend(cf());
    b.extend(pf(Some((true, 0x2013)), Some(468), Some(288)));
    b.extend(cf());
    atom(rt::TEXT_MASTER_STYLE, 1, &b)
}

/// The half-body style as a real deck stores it: each level names itself (text types from
/// centre-body on); level 1 sets only left margin 0, level 2 sets nothing.
fn half_body_style() -> Vec<u8> {
    let mut b = 2u16.to_le_bytes().to_vec();
    b.extend(0u16.to_le_bytes());
    b.extend(pf(None, Some(0), None));
    b.extend(cf());
    b.extend(1u16.to_le_bytes());
    b.extend(pf(None, None, None));
    b.extend(cf());
    atom(rt::TEXT_MASTER_STYLE, 7, &b)
}

fn master() -> Vec<u8> {
    container(rt::MAIN_MASTER, 0, &[slide_atom(1, 0, 0), body_style(), half_body_style(), drawing(None, &[])])
}

/// A `TextRulerAtom` ([MS-PPT] 2.9.39) with only `fIndentN` set for each given (level, indent).
fn indent_only_ruler(levels: &[(u32, u16)]) -> Vec<u8> {
    let mut mask = 0u32;
    let mut body = vec![];
    for (l, i) in levels {
        mask |= 1 << (8 + l);
        body.extend_from_slice(&i.to_le_bytes());
    }
    atom(rt::TEXT_RULER, 0, &[&mask.to_le_bytes()[..], &body].concat())
}

/// A one-slide deck with a half-body placeholder holding "First" at level 1 and "Second" at
/// level 2, its text box also holding `extra` records.
fn import(extra: Vec<Vec<u8>>) -> deckcraft_model::Presentation {
    let mut style = vec![];
    for (count, level) in [(6u32, 0u16), (7, 1)] {
        style.extend_from_slice(&count.to_le_bytes());
        style.extend_from_slice(&level.to_le_bytes());
        style.extend(pf(None, None, None));
    }
    style.extend_from_slice(&13u32.to_le_bytes());
    style.extend(cf());
    let mut kids = vec![atom(rt::STYLE_TEXT_PROP, 0, &style)];
    kids.extend(extra);
    let shape =
        container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), anchor(1400, 300, 2800, 3800), placeholder(0x0E), text_box(7, "First\rSecond", &kids)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(8, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, master(), slide, &[]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// (left margin, indent) in points of each paragraph.
fn margins(p: &deckcraft_model::Presentation) -> Vec<(f64, f64)> {
    let tb = p.slides[0].shapes.iter().find_map(|s| s.text.as_ref()).unwrap();
    assert_eq!(tb.text(), "First\nSecond");
    tb.paragraphs.iter().map(|p| (p.props.margin_left.unwrap(), p.props.indent.unwrap())).collect()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn half_body_bullet_level_keeps_its_hanging_indent() {
    let m = margins(&import(vec![]));
    // Level 1: the half-body's own left margin 0, no indent.
    assert!(close(m[0].0, 0.0) && close(m[0].1, 0.0), "level 1: {:?}", m[0]);
    // Level 2: text at the body's 468 / 8 = 58.5 pt, bullet hanging at 288 / 8 = 36 pt.
    let (margin, indent) = m[1];
    assert!(margin > 0.0 && close(margin, 58.5), "level 2 margin: {margin}");
    assert!(indent < 0.0 && close(indent, -22.5), "level 2 indent: {indent}");
    // The bullet stays where it was drawn before (marL 0, indent 36 pt).
    assert!(close(margin + indent, 36.0), "level 2 bullet position: {}", margin + indent);
}

#[test]
fn an_indent_only_ruler_keeps_the_masters_text_position() {
    // The shape's ruler moves the level-2 bullet to 45 pt (360) and sets no left margin: the
    // text stays at the master's 58.5 pt.
    let m = margins(&import(vec![indent_only_ruler(&[(1, 360)])]));
    let (margin, indent) = m[1];
    assert!(close(margin, 58.5), "level 2 margin: {margin}");
    assert!(close(indent, -13.5), "level 2 indent: {indent}");
}
