//! A `.ppt` bullet with no size of its own ([MS-PPT] 2.9.20 TextPFException: `bulletHasSize` clear or
//! absent) draws at the text size, so the imported slide paragraph says so (`a:buSzTx`, ECMA-376 Part 1
//! 21.1.2.4.10) instead of inheriting the master level style's bullet size. Measured on PowerPoint's PDF
//! of real decks: masters with 155% and 65% level sizes, slide bullets drawn at 100% of the text.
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

/// A PF exception: `mask`, then `bulletFlags` (when mask bits 0-3 are used), `bulletChar` (bit 7) and
/// `bulletSize` (bit 6) when present in the mask.
fn pf(mask: u32, flags: u16, size: Option<i16>) -> Vec<u8> {
    let mut v = mask.to_le_bytes().to_vec();
    if mask & 0xF != 0 {
        v.extend_from_slice(&flags.to_le_bytes());
    }
    if mask & 0x80 != 0 {
        v.extend_from_slice(&0x2022u16.to_le_bytes());
    }
    if let Some(s) = size {
        v.extend_from_slice(&s.to_le_bytes());
    }
    v
}

/// One slide with a text box of four paragraphs:
/// 0 bullet with its own size (50%), 1 bullet with bulletHasSize explicitly clear,
/// 2 bullet with no bulletHasSize in the mask, 3 no bullet.
fn import() -> Presentation {
    let pfs = [
        pf(0xC9, 0x0009, Some(50)), // hasBullet, bulletHasSize, bulletChar, bulletSize
        pf(0x89, 0x0001, None),     // hasBullet, bulletHasSize (clear), bulletChar
        pf(0x81, 0x0001, None),     // hasBullet, bulletChar
        pf(0x01, 0x0000, None),     // hasBullet clear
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
    let fonts = [entity("Arial")];
    let (cu, doc, pics) = streams_full_fonts(0xE391_C05F, master(), slide, &[], &[], &[], &[], &fonts);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn paras(p: &Presentation) -> Vec<ParaProps> {
    let shape = p.slides[0].shapes.iter().find(|s| s.text.is_some()).unwrap();
    shape.text.as_ref().unwrap().paragraphs.iter().map(|p| p.props.clone()).collect()
}

#[test]
fn bullet_without_own_size_follows_text() {
    let p = paras(&import());
    assert_eq!(p[1].bullet_size, None);
    assert_eq!(p[1].bullet_size_follow_text, Some(true), "bulletHasSize clear");
    assert_eq!(p[2].bullet_size, None);
    assert_eq!(p[2].bullet_size_follow_text, Some(true), "bulletHasSize absent");
}

#[test]
fn own_bullet_size_and_no_bullet_are_unchanged() {
    let p = paras(&import());
    assert_eq!(p[0].bullet_size, Some(0.5));
    assert_eq!(p[0].bullet_size_follow_text, None);
    assert_eq!(p[3].bullet_size_follow_text, None);
}

#[test]
fn size_follow_text_survives_save_as_pptx() {
    let p = import();
    let bytes = deckcraft_engine::cmd::file::save_bytes(&p, "pptx").unwrap();
    let back = deckcraft_engine::cmd::file::open_presentation("Bullets.pptx", &bytes).unwrap();
    let shape = back.slides[0].shapes.iter().find(|s| s.text.is_some()).unwrap();
    let paras = &shape.text.as_ref().unwrap().paragraphs;
    assert_eq!(paras[1].props.bullet_size, None);
    assert_eq!(paras[1].props.bullet_size_follow_text, Some(true));
    assert_eq!(paras[0].props.bullet_size, Some(0.5));
}
