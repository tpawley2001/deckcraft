//! Bulleted paragraphs in .ppt table cells (a group whose `tableProperties` has `fIsTable`,
//! [MS-ODRAW] 2.3.4.36) get NO automatic hang: PowerPoint opens a .ppt table as a native table and
//! draws a cell paragraph whose level has no hanging room (resolved left margin == bullet
//! position) with the bullet at the cell's left inset, the text right after the bullet character
//! and wrapped lines back at the left inset (`marL` 0, `indent` 0).
//!
//! Measured on PowerPoint's PDF export of govdocs 9baa28b383 slide 2 (16 pt Times, bullet "-",
//! cell text " active cooling", cell ruler `f8000000 0000 2001 4002 6003 8004`: left margins 0,
//! 288, 576, 864, 1152 for levels 1-5, no indents): "- active cooling" with one space between dash
//! and text, and the wrapped line "thermal conductivity &" starts under the dash. Before this fix
//! the importer gave these paragraphs the text-box automatic hang (`marL` 13.8 pt, `indent`
//! -13.8 pt at 16 pt), so the text sat a tab's width right of the dash and wrapped one word earlier.
//!
//! The automatic hang for plain text boxes with a ruler (`tests_textbox_auto_hang.rs`) is unchanged.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{Presentation, ShapeKind};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, le32, slide_atom, streams_with_master, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::text::tests::cf_bytes;

const TABLE_PROPERTIES: u16 = 0x039F;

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

/// The corpus cell's ruler: left margins for levels 1 to 5 (0, 288, 576, 864, 1152), no indents.
fn cell_ruler() -> Vec<u8> {
    atom(rt::TEXT_RULER, 0, &[0xF8, 0, 0, 0, 0, 0, 0x20, 0x01, 0x40, 0x02, 0x60, 0x03, 0x80, 0x04])
}

const TEXT: &str = " active cooling";

/// The client text box: one bulleted 16 pt paragraph `TEXT` of `text_type` with `ruler`.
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

/// A one-row table of two 180 x 60 pt cells at (60, 100) pt; the second cell holds the bulleted
/// paragraph. Returns that paragraph's (left margin, indent) in points.
fn table_cell(text_type: u32, ruler: Vec<u8>) -> (f64, f64) {
    let group = container(
        rt::SP_CONTAINER,
        0,
        &[atom(rt::FSPGR, 1, &le32(&[480, 800, 3360, 1280])), fsp(0, 2060, 0x201), fopt(&[(TABLE_PROPERTIES, 1)]), anchor(800, 480, 3360, 1280)],
    );
    let left = container(
        rt::SP_CONTAINER,
        0,
        &[fsp(1, 2061, 0xA02), fopt(&[]), atom(rt::CHILD_ANCHOR, 0, &le32(&[480, 800, 1920, 1280])), text_box(4, "Issue", &[])],
    );
    let right = container(
        rt::SP_CONTAINER,
        0,
        &[fsp(1, 2062, 0xA02), fopt(&[]), atom(rt::CHILD_ANCHOR, 0, &le32(&[1920, 800, 3360, 1280])), bulleted(text_type, ruler)],
    );
    let p = deck(container(rt::SPGR_CONTAINER, 0, &[group, left, right]));
    let ShapeKind::Table(t) = &p.slides[0].shapes[0].kind else { panic!("expected a table, got {:?}", p.slides[0].shapes[0].kind) };
    let c = t.cell(0, 1).unwrap();
    assert_eq!(c.text.text(), TEXT);
    let props = &c.text.paragraphs[0].props;
    (props.margin_left.unwrap_or(0.0), props.indent.unwrap_or(0.0))
}

/// The same paragraph in a plain text box (not a table). Returns (left margin, indent) in points.
fn text_box_para(ruler: Vec<u8>) -> (f64, f64) {
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(202, 2050, 0xA00), anchor(1400, 300, 2800, 3800), bulleted(4, ruler)]);
    let p = deck(shape);
    let tb = p.slides[0].shapes.iter().find_map(|s| s.text.as_ref()).unwrap();
    let props = &tb.paragraphs[0].props;
    (props.margin_left.unwrap_or(0.0), props.indent.unwrap_or(0.0))
}

#[test]
fn table_cell_with_the_corpus_ruler_has_no_automatic_hang() {
    // Text type 7 (HalfBody, as in the corpus deck) and 4 (Other).
    assert_eq!(table_cell(7, cell_ruler()), (0.0, 0.0));
    assert_eq!(table_cell(4, cell_ruler()), (0.0, 0.0));
}

#[test]
fn table_cell_with_the_default_ruler_has_no_automatic_hang() {
    assert_eq!(table_cell(4, default_ruler()), (0.0, 0.0));
}

/// Guard: a plain text box with a ruler keeps PowerPoint's automatic hang (13.8 pt at 16 pt).
#[test]
fn plain_text_box_keeps_the_automatic_hang() {
    let (m, i) = text_box_para(default_ruler());
    assert!((m - 13.8).abs() <= 0.5, "16 pt margin: {m}");
    assert!((i + m).abs() < 1e-9, "indent {i}: the bullet must stay at 0");
}
