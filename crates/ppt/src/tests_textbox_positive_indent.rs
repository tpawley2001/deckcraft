//! Bulleted paragraphs in plain .ppt text boxes (text type Other, own `TextRulerAtom`, [MS-PPT] 2.9.39)
//! whose first-line `indent` lies RIGHT of the `leftMargin` ([MS-PPT] 2.9.18) hang the bullet at the
//! left margin and start the text at the indent, with no automatic hang gap.
//!
//! Measured from PowerPoint's PDF export (text box, master Other style leftMargin 288 / 576, ruler
//! indent 503 / 795, master units 576 per inch): bullets at 36.0 and 72.0 pt, text at 62.9 and 99.4 pt
//! from the text area's left edge, at 20 and 18 pt text.
//!
//! In DrawingML terms (ECMA-376 21.1.2.2.7): `marL` = indent position, `indent` = leftMargin - indent.
#![allow(clippy::unwrap_used)]

use super::{MASTER_ID, anchor, drawing, fsp, placeholder, slide_atom, streams_with_master, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::text::tests::cf_bytes;

/// A TextPFException ([MS-PPT] 2.9.18) with, when given, a bullet (on/off, "•" in font 0 =
/// Arial), left margin and indent.
fn pf(bullet: Option<bool>, margin: Option<u16>, indent: Option<u16>) -> Vec<u8> {
    let mut mask = 0u32;
    let mut body = vec![];
    if let Some(on) = bullet {
        mask |= 1 | 2 | (1 << 7) | (1 << 4); // hasBullet, bulletHasFont, bulletChar, bulletFont
        let flags = if on { 0b11u16 } else { 0b10 };
        body.extend_from_slice(&flags.to_le_bytes());
        body.extend_from_slice(&0x2022u16.to_le_bytes());
        body.extend_from_slice(&0u16.to_le_bytes());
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

/// A one-level master style of `instance` with the given left margin and indent, no bullet.
fn style(instance: u16, margin: u16, indent: u16) -> Vec<u8> {
    let mut b = 1u16.to_le_bytes().to_vec();
    if instance >= 5 {
        b.extend(0u16.to_le_bytes());
    }
    b.extend(pf(Some(false), Some(margin), Some(indent)));
    b.extend(cf());
    atom(rt::TEXT_MASTER_STYLE, instance, &b)
}

/// The master: body (1) hanging 27 pt (left margin 216, indent 0), Other (4) at 0 / 0.
fn master() -> Vec<u8> {
    container(rt::MAIN_MASTER, 0, &[slide_atom(1, 0, 0), style(1, 216, 0), style(4, 0, 0), drawing(None, &[])])
}

/// A deck with one shape of `text_type` (a body placeholder when `ph`) holding one paragraph
/// "Point" at `size` pt, bullet on or off, with the given ruler; returns (left margin, indent).
fn import(text_type: u32, ph: bool, size: u16, bullet: bool, ruler: Vec<u8>) -> (f64, f64) {
    let mut st = 6u32.to_le_bytes().to_vec();
    st.extend(0u16.to_le_bytes());
    st.extend(pf(Some(bullet), None, None));
    st.extend(6u32.to_le_bytes());
    st.extend(cf_bytes(false, 0, size, [0, 0, 0]));
    let kids = vec![atom(rt::STYLE_TEXT_PROP, 0, &st), ruler];
    let mut parts = vec![fsp(202, 2050, 0xA00), anchor(1400, 300, 2800, 3800)];
    if ph {
        parts.push(placeholder(0x0E));
    }
    parts.push(text_box(text_type, "Point", &kids));
    let shape = container(rt::SP_CONTAINER, 0, &parts);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, master(), slide, &[]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    let p = crate::import(&bytes).unwrap();
    let tb = p.slides[0].shapes.iter().find_map(|s| s.text.as_ref()).unwrap();
    assert_eq!(tb.text(), "Point");
    let props = &tb.paragraphs[0].props;
    (props.margin_left.unwrap(), props.indent.unwrap())
}

/// A ruler for level 1 with an optional left margin and an optional indent (master units).
fn ruler(margin: Option<u16>, indent: Option<u16>) -> Vec<u8> {
    let mut mask = 0u32;
    let mut body = vec![];
    if let Some(m) = margin {
        mask |= 1 << 3;
        body.extend(m.to_le_bytes());
    }
    if let Some(i) = indent {
        mask |= 1 << 8;
        body.extend(i.to_le_bytes());
    }
    atom(rt::TEXT_RULER, 0, &[&mask.to_le_bytes()[..], &body].concat())
}

fn close(got: f64, want: f64, what: &str) {
    assert!((got - want).abs() <= 0.01, "{what}: got {got}, want {want}");
}

#[test]
fn bullet_hangs_at_left_margin_when_indent_is_right_of_it() {
    // leftMargin 288 (36 pt), indent 503 (62.875 pt): bullet at 36 pt, text at 62.875 pt.
    let (m, i) = import(4, false, 20, true, ruler(Some(288), Some(503)));
    close(m, 62.875, "marL");
    close(i, -26.875, "indent");
}

#[test]
fn indent_only_ruler_takes_left_margin_from_the_master() {
    // The master's Other level 1 is 0 / 0, so the bullet sits at the left edge and the text at 62.875 pt.
    let (m, i) = import(4, false, 20, true, ruler(None, Some(503)));
    close(m, 62.875, "marL");
    close(i, -62.875, "indent");
}

#[test]
fn positive_indent_hang_does_not_depend_on_text_size() {
    for size in [10u16, 18, 32] {
        let (m, i) = import(4, false, size, true, ruler(Some(576), Some(795)));
        close(m, 99.375, &format!("{size} pt marL"));
        close(i, -27.375, &format!("{size} pt indent"));
    }
}

#[test]
fn unbulleted_paragraph_keeps_its_first_line_indent() {
    let (m, i) = import(4, false, 20, false, ruler(Some(288), Some(503)));
    close(m, 36.0, "marL");
    close(i, 26.875, "indent");
}

#[test]
fn equal_margin_and_indent_still_get_the_automatic_hang() {
    // Unchanged: no room between bullet and text -> PowerPoint's automatic hang (17.75 pt at 24 pt).
    let (m, i) = import(4, false, 24, true, ruler(Some(288), Some(288)));
    close(m, 36.0 + 17.75, "marL");
    close(i, -17.75, "indent");
}
