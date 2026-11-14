//! Bulleted paragraphs in .ppt PLACEHOLDERS get NO automatic hang: PowerPoint draws a placeholder
//! paragraph whose level has no hanging room (resolved left margin == bullet position) with the
//! bullet at its position, the first line's text right after the bullet glyph and wrapped lines
//! back under the bullet (`marL` and `indent` as resolved).
//!
//! Measured on PowerPoint's PDF export of real decks: a body placeholder with its own ruler, bullet
//! 36.0-45.4 pt, first-line text at 45.4 pt, wrapped line at 36.0 pt (77 paragraphs in one deck);
//! two more body-placeholder decks show the same. The automatic hang for plain text boxes with a
//! ruler (`tests_textbox_auto_hang.rs`) is unchanged.
#![allow(clippy::unwrap_used)]

use deckcraft_model::Presentation;

use super::{MASTER_ID, anchor, drawing, fsp, placeholder, slide_atom, streams_with_master, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::text::tests::cf_bytes;

/// A TextPFException ([MS-PPT] 2.9.18): bullet on, "-" in font 0.
fn pf_dash() -> Vec<u8> {
    let mask: u32 = 1 | 2 | (1 << 7) | (1 << 4); // hasBullet, bulletHasFont, bulletChar, bulletFont
    let mut b = mask.to_le_bytes().to_vec();
    b.extend(0b11u16.to_le_bytes());
    b.extend(u16::from(b'-').to_le_bytes());
    b.extend(0u16.to_le_bytes());
    b
}

/// A one-level master style of `instance` at left margin 0, indent 0, no bullet.
fn style(instance: u16) -> Vec<u8> {
    let mut b = 1u16.to_le_bytes().to_vec();
    if instance >= 5 {
        b.extend(0u16.to_le_bytes());
    }
    let mask: u32 = 1 | (1 << 8) | (1 << 10); // hasBullet, leftMargin, indent
    b.extend(mask.to_le_bytes());
    b.extend(0b10u16.to_le_bytes());
    b.extend(0u16.to_le_bytes());
    b.extend(0u16.to_le_bytes());
    b.extend(0u32.to_le_bytes()); // empty TextCFException
    atom(rt::TEXT_MASTER_STYLE, instance, &b)
}

fn master() -> Vec<u8> {
    container(rt::MAIN_MASTER, 0, &[slide_atom(1, 0, 0), style(1), style(4), drawing(None, &[])])
}

/// PowerPoint's default text box ruler: left margins for levels 2 to 5 only.
fn default_ruler() -> Vec<u8> {
    atom(rt::TEXT_RULER, 0, &[0xF0, 0, 0, 0, 0xD4, 0x01, 0xD0, 0x02, 0xF0, 0x03, 0x10, 0x05])
}

/// A ruler with level 1 left margin `lm1` and indent 0, both explicit (mask bits 3 and 8).
fn level1_ruler(lm1: u16) -> Vec<u8> {
    let mut b = 0x108u32.to_le_bytes().to_vec();
    b.extend(lm1.to_le_bytes());
    b.extend(0u16.to_le_bytes());
    atom(rt::TEXT_RULER, 0, &b)
}

const TEXT: &str = "Bulleted placeholder text";

/// One bulleted 16 pt paragraph `TEXT` of `text_type` with `ruler`.
fn bulleted(text_type: u32, ruler: Vec<u8>) -> Vec<u8> {
    let n = u32::try_from(TEXT.encode_utf16().count() + 1).unwrap();
    let mut st = n.to_le_bytes().to_vec();
    st.extend(0u16.to_le_bytes());
    st.extend(pf_dash());
    st.extend(n.to_le_bytes());
    st.extend(cf_bytes(false, 0, 16, [0, 0, 0]));
    text_box(text_type, TEXT, &[atom(rt::STYLE_TEXT_PROP, 0, &st), ruler])
}

fn deck(shape: Vec<u8>) -> Presentation {
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, master(), slide, &[]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// (left margin, indent) in points of the bulleted paragraph.
fn para(p: &Presentation) -> (f64, f64) {
    let tb = p.slides[0].shapes.iter().find_map(|s| s.text.as_ref().filter(|t| t.text() == TEXT)).unwrap();
    let props = &tb.paragraphs[0].props;
    (props.margin_left.unwrap_or(0.0), props.indent.unwrap_or(0.0))
}

/// A body placeholder (type 0x0E, text type Body) holding the paragraph with `ruler`.
fn body_placeholder(ruler: Vec<u8>) -> (f64, f64) {
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), anchor(1400, 300, 2800, 3800), placeholder(0x0E), bulleted(1, ruler)]);
    let p = deck(shape);
    assert!(p.slides[0].shapes.iter().any(|s| s.ph_type().is_some()), "the shape must import as a placeholder");
    para(&p)
}

#[test]
fn body_placeholder_with_the_default_ruler_has_no_automatic_hang() {
    assert_eq!(body_placeholder(default_ruler()), (0.0, 0.0));
}

#[test]
fn body_placeholder_with_explicit_zero_level1_has_no_automatic_hang() {
    assert_eq!(body_placeholder(level1_ruler(0)), (0.0, 0.0));
}

/// Guard: a real hang from the ruler (216 master units = 27 pt, indent 0) is kept as is.
#[test]
fn body_placeholder_with_a_ruler_hang_keeps_it() {
    let (m, i) = body_placeholder(level1_ruler(216));
    assert!((m - 27.0).abs() < 1e-6, "margin {m}");
    assert!((i + 27.0).abs() < 1e-6, "indent {i}");
}

/// Guard: a plain text box with a ruler keeps PowerPoint's automatic hang (13.8 pt at 16 pt).
#[test]
fn plain_text_box_keeps_the_automatic_hang() {
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(202, 2050, 0xA00), anchor(1400, 300, 2800, 3800), bulleted(4, default_ruler())]);
    let (m, i) = para(&deck(shape));
    assert!((m - 13.8).abs() <= 0.5, "16 pt margin: {m}");
    assert!((i + m).abs() < 1e-9, "indent {i}: the bullet must stay at 0");
}
