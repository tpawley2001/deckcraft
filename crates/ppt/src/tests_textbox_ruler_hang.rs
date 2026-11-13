//! Bulleted paragraphs in plain .ppt text boxes (text type Other) that carry NO `TextRulerAtom`
//! ([MS-PPT] 2.9.39) get no automatic hang: PowerPoint draws the bullet at the left edge and the text
//! right after it, wrapped lines under the bullet (measured on PowerPoint's PDF export of 9 real
//! decks, 12-28 pt). The automatic hang (`tests_textbox_auto_hang.rs`) is only for text boxes with
//! their own ruler, such as PowerPoint's default one.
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

/// PowerPoint's default text box ruler: left margins for levels 2 to 5 only.
fn default_ruler() -> Vec<u8> {
    atom(rt::TEXT_RULER, 0, &[0xF0, 0, 0, 0, 0xD4, 0x01, 0xD0, 0x02, 0xF0, 0x03, 0x10, 0x05])
}

/// A deck with one shape of `text_type` (a body placeholder when `ph`) holding one paragraph
/// "Point" at `size` pt, bullet on or off, with the given ruler; returns (left margin, indent).
fn import(text_type: u32, ph: bool, size: u16, bullet: bool, ruler: Option<Vec<u8>>) -> (f64, f64) {
    let mut st = 6u32.to_le_bytes().to_vec();
    st.extend(0u16.to_le_bytes());
    st.extend(pf(Some(bullet), None, None));
    st.extend(6u32.to_le_bytes());
    st.extend(cf_bytes(false, 0, size, [0, 0, 0]));
    let mut kids = vec![atom(rt::STYLE_TEXT_PROP, 0, &st)];
    kids.extend(ruler);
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

#[test]
fn bulleted_textbox_without_a_ruler_is_not_hung() {
    assert_eq!(import(4, false, 24, true, None), (0.0, 0.0), "24 pt");
    assert_eq!(import(4, false, 16, true, None), (0.0, 0.0), "16 pt");
}

#[test]
fn bulleted_textbox_with_the_default_ruler_keeps_the_automatic_hang() {
    let (m, i) = import(4, false, 24, true, Some(default_ruler()));
    assert!((m - 17.75).abs() <= 0.1, "24 pt margin: {m}");
    assert!((i + m).abs() < 1e-9, "24 pt indent: {i}");
}
