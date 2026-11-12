//! A bullet font keeps its `FontEntityAtom`'s `lfCharSet` and `lfPitchAndFamily` ([MS-PPT] 2.9.8)
//! as DrawingML font attributes, so symbol-charset bullet fonts export and copy as such.
#![allow(clippy::unwrap_used)]

use deckcraft_model::Presentation;
use deckcraft_model::text::FontAttrs;

use super::{MASTER_ID, anchor, fsp, master, slide_atom, streams_full_fonts, text_box, utf16};
use crate::doc::rt;
use crate::record::build::{atom, container};

/// A `FontEntityAtom` body `len` bytes long: the face name, then `charset` at byte 64 and
/// `pitch_family` at byte 67 when the body holds them.
fn entity(name: &str, charset: u8, pitch_family: u8, len: usize) -> Vec<u8> {
    let mut b = utf16(name);
    b.resize(68, 0);
    b[64] = charset;
    b[67] = pitch_family;
    b.truncate(len);
    b
}

/// A PF exception: bullet on with its own font `font` and character U+00C8.
fn bullet_pf(font: u16) -> Vec<u8> {
    let mut v = 0x0000_0093u32.to_le_bytes().to_vec(); // hasBullet, bulletHasFont, bulletFont, bulletChar
    v.extend_from_slice(&0x0003u16.to_le_bytes()); // bulletFlags: hasBullet, hasFont
    v.extend_from_slice(&0x00C8u16.to_le_bytes()); // bulletChar
    v.extend_from_slice(&font.to_le_bytes()); // bulletFontRef
    v
}

/// One slide with a text box of three paragraphs, bulleted with fonts 0, 1 and 2 of `fonts`.
fn import(fonts: &[Vec<u8>]) -> Presentation {
    let mut style = vec![];
    for (n, font) in [(2u32, 0u16), (2, 1), (2, 2)] {
        style.extend_from_slice(&n.to_le_bytes());
        style.extend_from_slice(&0u16.to_le_bytes());
        style.extend_from_slice(&bullet_pf(font));
    }
    style.extend_from_slice(&6u32.to_le_bytes());
    style.extend_from_slice(&0u32.to_le_bytes()); // CF: nothing
    let shape = container(
        rt::SP_CONTAINER,
        0,
        &[fsp(202, 2049, 0xA00), anchor(400, 500, 5260, 3000), text_box(4, "A\rB\rC\r", &[atom(rt::STYLE_TEXT_PROP, 0, &style)])],
    );
    let patriarch = container(rt::SP_CONTAINER, 0, &[atom(rt::FSPGR, 1, &[0; 16]), fsp(0, 1024, 0x5)]);
    let drawing = container(rt::DRAWING, 0, &[container(rt::DG_CONTAINER, 0, &[container(rt::SPGR_CONTAINER, 0, &[patriarch, shape])])]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing]);
    let (cu, doc, pics) = streams_full_fonts(0xE391_C05F, master(), slide, &[], &[], &[], &[], fonts);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

#[test]
fn bullet_fonts_keep_charset_and_pitch_family() {
    let p = import(&[entity("PressWriter Symbols", 2, 0x02, 68), entity("Arial", 0, 0x22, 68), entity("Short", 2, 2, 64)]);
    let shape = p.slides[0].shapes.iter().find(|s| s.text.is_some()).unwrap();
    let paras = &shape.text.as_ref().unwrap().paragraphs;
    let font = |i: usize| paras[i].props.bullet_font.clone();
    let attrs = |i: usize| paras[i].props.bullet_font_attrs.clone();

    assert_eq!(font(0).as_deref(), Some("PressWriter Symbols"));
    assert_eq!(attrs(0), Some(FontAttrs { charset: Some(2), pitch_family: Some(2), panose: None }));
    assert_eq!(font(1).as_deref(), Some("Arial"));
    assert_eq!(attrs(1), Some(FontAttrs { charset: Some(0), pitch_family: Some(0x22), panose: None }));
    // A truncated entity: the name, no attributes, no panic.
    assert_eq!(font(2).as_deref(), Some("Short"));
    assert_eq!(attrs(2), None);
}

#[test]
fn bullet_font_attrs_survive_save_as_pptx() {
    let p = import(&[entity("PressWriter Symbols", 2, 0x02, 68), entity("Arial", 0, 0x22, 68), entity("Short", 2, 2, 64)]);
    let bytes = deckcraft_engine::cmd::file::save_bytes(&p, "pptx").unwrap();
    let back = deckcraft_engine::cmd::file::open_presentation("Bullets.pptx", &bytes).unwrap();
    let shape = back.slides[0].shapes.iter().find(|s| s.text.is_some()).unwrap();
    let para = &shape.text.as_ref().unwrap().paragraphs[0].props;
    assert_eq!(para.bullet_font.as_deref(), Some("PressWriter Symbols"));
    assert_eq!(para.bullet_font_attrs, Some(FontAttrs { charset: Some(2), pitch_family: Some(2), panose: None }));
}

#[test]
fn shift_jis_charset_is_a_signed_byte() {
    let p = import(&[entity("Mincho Sample", 0x80, 0x11, 68), entity("Arial", 0, 0, 68), entity("Arial", 0, 0, 68)]);
    let shape = p.slides[0].shapes.iter().find(|s| s.text.is_some()).unwrap();
    let a = shape.text.as_ref().unwrap().paragraphs[0].props.bullet_font_attrs.clone().unwrap();
    assert_eq!((a.charset, a.pitch_family), (Some(-128), Some(0x11)));
}
