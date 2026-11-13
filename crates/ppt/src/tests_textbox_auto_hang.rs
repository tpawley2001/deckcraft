//! Bulleted paragraphs in plain .ppt text boxes whose level has no hanging room (left margin 0,
//! indent 0) get PowerPoint's automatic hang: the bullet stays at the text area's left edge and the
//! text, with its wrapped lines, starts to its right.
//!
//! Such text boxes (text type Other = 4) take the master's Other style (`TextMasterStyleAtom`
//! instance 4, [MS-PPT] 2.9.35), level 1 left margin 0 and indent 0, and carry PowerPoint's
//! default `TextRulerAtom` ([MS-PPT] 2.9.39) `f0000000 d401 d002 f003 1005`, which sets left
//! margins for levels 2 to 5 only.
//!
//! Measured from PowerPoint's PDF export (bullet left -> text left, Arial "•" at 100 %):
//!
//! | text size | gap |
//! |---|---|
//! | 10 pt | 9.2 pt |
//! | 16 pt | 13.8 to 14.2 pt |
//! | 24 pt | 17.76 pt (= 142 master units, the same as a ruler with left margin 142, indent 0) |
//!
//! Rule: `hang = 17.75 + K * ln(size / 24)` with `K = (17.75 - 9.2) / ln 2.4` (about 9.77), which
//! gives 9.2 pt at 10 pt, 13.79 pt at 16 pt and 17.75 pt at 24 pt: every row within 0.5 pt.
//! The physical candidates do not fit all three rows: the Arial bullet's advance (0.35 em) plus a
//! fixed gap misses 10 pt or 24 pt by over 3 pt, and a linear `a * size + b` through 10 and 24 pt
//! gives 12.9 pt at 16 pt. Outside the measured range the hang is kept between 0.6 and 0.92 of
//! the text size. The new left margin is the bullet's position plus the hang and the indent is
//! minus the hang, so the bullet does not move.
//!
//! Master units: 576 per inch, so 8 per point.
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

/// A ruler with level 1 left margin `margin` and indent `indent`.
fn level1_ruler(margin: u16, indent: u16) -> Vec<u8> {
    let mut b = ((1u32 << 3) | (1 << 8)).to_le_bytes().to_vec();
    b.extend(margin.to_le_bytes());
    b.extend(indent.to_le_bytes());
    atom(rt::TEXT_RULER, 0, &b)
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

#[test]
fn bulleted_textbox_paragraph_without_hang_gets_powerpoints_automatic_hang() {
    let (m, i) = import(4, false, 24, true, default_ruler());
    assert!((m - 17.75).abs() <= 0.1, "24 pt margin: {m}");
    assert!((i + m).abs() < 1e-9, "24 pt indent: {i}, bullet must stay at 0");
    let (m, i) = import(4, false, 16, true, default_ruler());
    assert!((m - 14.0).abs() <= 0.5, "16 pt margin: {m}");
    assert!((i + m).abs() < 1e-9, "16 pt indent: {i}");
    let (m, i) = import(4, false, 10, true, default_ruler());
    assert!((m - 9.1).abs() <= 0.5, "10 pt margin: {m}");
    assert!((i + m).abs() < 1e-9, "10 pt indent: {i}");
}

#[test]
fn without_a_bullet_the_paragraph_is_not_hung() {
    assert_eq!(import(4, false, 24, false, default_ruler()), (0.0, 0.0));
}

#[test]
fn a_ruler_hang_is_kept_as_is() {
    assert_eq!(import(4, false, 24, true, level1_ruler(142, 0)), (17.75, -17.75));
}

#[test]
fn a_placeholder_with_the_masters_hang_is_unchanged() {
    assert_eq!(import(1, true, 24, true, default_ruler()), (27.0, -27.0));
}
