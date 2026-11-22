//! A plain .ppt text box whose ruler has tabs but no settings for the paragraph's level keeps the
//! resolved margin and indent. Rulers with no tabs and no level settings retain the automatic hang.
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

/// PowerPoint's default text box ruler: left margins for levels 2 to 5 only (level 1 unset).
fn default_ruler() -> Vec<u8> {
    atom(rt::TEXT_RULER, 0, &[0xF0, 0, 0, 0, 0xD4, 0x01, 0xD0, 0x02, 0xF0, 0x03, 0x10, 0x05])
}

/// The ruler seen in real files: left margins for ALL five levels, level 1 = 0 (mask 0xF8), no indents.
fn all_levels_ruler() -> Vec<u8> {
    atom(rt::TEXT_RULER, 0, &[0xF8, 0, 0, 0, 0, 0, 0xD4, 0x01, 0xD0, 0x02, 0xF0, 0x03, 0x10, 0x05])
}

/// A ruler with level 1 left margin `margin` and indent `indent`.
fn level1_ruler(margin: u16, indent: u16) -> Vec<u8> {
    let mut b = ((1u32 << 3) | (1 << 8)).to_le_bytes().to_vec();
    b.extend(margin.to_le_bytes());
    b.extend(indent.to_le_bytes());
    atom(rt::TEXT_RULER, 0, &b)
}

/// A ruler containing only tab stops or a default tab size.
fn tab_ruler(mask: u32) -> Vec<u8> {
    let mut b = mask.to_le_bytes().to_vec();
    if mask & 1 != 0 {
        b.extend(411u16.to_le_bytes());
    }
    if mask & 4 != 0 {
        b.extend(5u16.to_le_bytes());
        for pos in [456i16, 912, 1368, 1824, 2280] {
            b.extend(pos.to_le_bytes());
            b.extend(0u16.to_le_bytes());
        }
    }
    atom(rt::TEXT_RULER, 0, &b)
}

/// The ruler with default tab, level 2/3/5 margins and indents.
fn partial_levels_tabs_ruler() -> Vec<u8> {
    // Mask 0x16b1: default tab, left margins and indents at levels 2, 3 and 5.
    let mut b = 0x16b1u32.to_le_bytes().to_vec();
    b.extend(411u16.to_le_bytes());
    for value in [144i16, 0, 216, 0, 360, 0] {
        b.extend(value.to_le_bytes());
    }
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
fn a_ruler_that_sets_level_one_margin_to_zero_keeps_the_bullet_unhung() {
    assert_eq!(import(4, false, 16, true, all_levels_ruler()), (0.0, 0.0));
    assert_eq!(import(1, false, 16, true, all_levels_ruler()), (0.0, 0.0));
    assert_eq!(import(4, false, 24, true, all_levels_ruler()), (0.0, 0.0));
}

#[test]
fn tab_settings_without_level_settings_suppress_the_hang() {
    assert_eq!(import(4, false, 24, true, tab_ruler(4)), (0.0, 0.0));
    assert_eq!(import(4, false, 24, true, tab_ruler(1)), (0.0, 0.0));
    assert_eq!(import(4, false, 24, true, partial_levels_tabs_ruler()), (0.0, 0.0));
}

#[test]
fn default_ruler_without_tabs_still_hangs_and_level_settings_keep_their_existing_rules() {
    let (m, i) = import(4, false, 24, true, default_ruler());
    assert!((i + 17.75).abs() <= 0.01, "default ruler indent: {i}");
    assert!((m - 17.75).abs() <= 0.01, "default ruler margin: {m}");
    assert_eq!(import(4, false, 24, true, level1_ruler(142, 0)), (17.75, -17.75));
    let (m, i) = import(4, false, 24, true, level1_ruler(142, 142));
    // A positive resolved indent keeps its own magnitude through the existing hang path.
    assert!((i + 17.75).abs() <= 0.01, "positive indent: {i}");
    assert!((m - 35.5).abs() <= 0.01, "positive-indent margin: {m}");
}

#[test]
fn the_default_ruler_still_gets_the_automatic_hang() {
    let (m, i) = import(4, false, 16, true, default_ruler());
    assert!((m - 14.0).abs() <= 0.5, "16 pt margin: {m}");
    assert!((i + m).abs() < 1e-9, "16 pt indent: {i}");
}

#[test]
fn a_ruler_hang_is_still_kept() {
    assert_eq!(import(4, false, 24, true, level1_ruler(142, 0)), (17.75, -17.75));
}

#[test]
fn a_ruler_that_sets_both_margin_and_indent_keeps_the_automatic_hang() {
    // Margin and indent both set and equal (no room): unchanged, the automatic hang still applies
    // (same rule as `tests_textbox_positive_indent::equal_margin_and_indent_still_get_the_automatic_hang`).
    let (m, i) = import(4, false, 24, true, level1_ruler(0, 0));
    assert!((m - 17.75).abs() <= 0.1, "24 pt margin: {m}");
    assert!((i + m).abs() < 1e-9, "24 pt indent: {i}");
}
