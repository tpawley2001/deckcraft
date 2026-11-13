//! A `.ppt` bullet with no font of its own ([MS-PPT] 2.9.20 TextPFException: `bulletHasFont` clear or
//! absent) draws in the paragraph's text font, so the imported paragraph says so (`a:buFontTx`,
//! ECMA-376 Part 1 21.1.2.4.7) instead of inheriting the master level style's bullet font.
#![allow(clippy::unwrap_used)]

use deckcraft_model::Presentation;
use deckcraft_model::text::ParaProps;

use super::{MASTER_ID, anchor, fsp, master, slide_atom, streams_full_fonts, text_box, utf16};
use crate::doc::rt;
use crate::record::build::{atom, container};

fn entity(name: &str) -> Vec<u8> {
    let mut b = utf16(name);
    b.resize(68, 0);
    b
}

/// A PF exception: `mask`, then `bulletFlags` (when mask bits 0-3 are used), `bulletChar` and
/// `bulletFontRef` when present in the mask.
fn pf(mask: u32, flags: u16, font: Option<u16>) -> Vec<u8> {
    let mut v = mask.to_le_bytes().to_vec();
    if mask & 0xF != 0 {
        v.extend_from_slice(&flags.to_le_bytes());
    }
    if mask & 0x80 != 0 {
        v.extend_from_slice(&0x2022u16.to_le_bytes());
    }
    if let Some(f) = font {
        v.extend_from_slice(&f.to_le_bytes());
    }
    v
}

/// One slide with a text box of four paragraphs:
/// 0 bullet with own font 1 ("Wingdings"), 1 bullet with bulletHasFont explicitly clear,
/// 2 bullet with no bulletHasFont in the mask, 3 no bullet.
fn import() -> Presentation {
    let pfs = [
        pf(0x93, 0x0003, Some(1)), // hasBullet, bulletHasFont, bulletFont, bulletChar
        pf(0x83, 0x0001, None),    // hasBullet, bulletHasFont (clear), bulletChar
        pf(0x81, 0x0001, None),    // hasBullet, bulletChar
        pf(0x01, 0x0000, None),    // hasBullet clear
    ];
    let mut style = vec![];
    for p in pfs {
        style.extend_from_slice(&2u32.to_le_bytes());
        style.extend_from_slice(&0u16.to_le_bytes());
        style.extend_from_slice(&p);
    }
    style.extend_from_slice(&8u32.to_le_bytes());
    style.extend_from_slice(&0u32.to_le_bytes()); // CF: nothing
    let shape = container(
        rt::SP_CONTAINER,
        0,
        &[fsp(202, 2049, 0xA00), anchor(400, 500, 5260, 3000), text_box(4, "A\rB\rC\rD\r", &[atom(rt::STYLE_TEXT_PROP, 0, &style)])],
    );
    let patriarch = container(rt::SP_CONTAINER, 0, &[atom(rt::FSPGR, 1, &[0; 16]), fsp(0, 1024, 0x5)]);
    let drawing = container(rt::DRAWING, 0, &[container(rt::DG_CONTAINER, 0, &[container(rt::SPGR_CONTAINER, 0, &[patriarch, shape])])]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing]);
    let fonts = [entity("Arial Narrow"), entity("Wingdings")];
    let (cu, doc, pics) = streams_full_fonts(0xE391_C05F, master(), slide, &[], &[], &[], &[], &fonts);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn paras(p: &Presentation) -> Vec<ParaProps> {
    let shape = p.slides[0].shapes.iter().find(|s| s.text.is_some()).unwrap();
    shape.text.as_ref().unwrap().paragraphs.iter().map(|p| p.props.clone()).collect()
}

#[test]
fn bullet_without_own_font_follows_text() {
    let p = paras(&import());
    assert_eq!(p[1].bullet_font, None);
    assert_eq!(p[1].bullet_font_follow_text, Some(true), "bulletHasFont clear");
    assert_eq!(p[2].bullet_font, None);
    assert_eq!(p[2].bullet_font_follow_text, Some(true), "bulletHasFont absent");
}

#[test]
fn own_bullet_font_and_no_bullet_are_unchanged() {
    let p = paras(&import());
    assert_eq!(p[0].bullet_font.as_deref(), Some("Wingdings"));
    assert_eq!(p[0].bullet_font_follow_text, None);
    assert_eq!(p[3].bullet_font, None);
    assert_eq!(p[3].bullet_font_follow_text, None);
}

#[test]
fn follow_text_survives_save_as_pptx() {
    let p = import();
    let bytes = deckcraft_engine::cmd::file::save_bytes(&p, "pptx").unwrap();
    let back = deckcraft_engine::cmd::file::open_presentation("Bullets.pptx", &bytes).unwrap();
    let shape = back.slides[0].shapes.iter().find(|s| s.text.is_some()).unwrap();
    let paras = &shape.text.as_ref().unwrap().paragraphs;
    assert_eq!(paras[1].props.bullet_font, None);
    assert_eq!(paras[1].props.bullet_font_follow_text, Some(true));
    assert_eq!(paras[0].props.bullet_font.as_deref(), Some("Wingdings"));
}
