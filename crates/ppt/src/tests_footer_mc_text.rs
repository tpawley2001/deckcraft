//! A .ppt footer field (the "*" a FooterMCAtom, RT 0x0FFA, marks) draws the governing header/footer
//! settings' FooterAtom text when they turn the footer on, in the "*" run's formatting: in a footer
//! placeholder or a plain text box, on a slide or a master. Without a FooterAtom, or with the footer
//! off, the field draws nothing. Measured on a government deck whose master footer boxes hold only "*":
//! PowerPoint draws the FooterAtom text on every slide.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{PhType, Presentation, Shape};

use super::{MASTER_ID, anchor, drawing, fsp, master_with, placeholder, slide_atom, streams_with_master, text_box, utf16};
use crate::doc::rt;
use crate::record::build::{atom, container};

const HEADERS_FOOTERS: u16 = 0x0FD9;
const HEADERS_FOOTERS_ATOM: u16 = 0x0FDA;
const CSTRING: u16 = 0x0FBA;
const FOOTER_MC: u16 = 0x0FFA;
const HAS_DATE: u16 = 1 << 0;
const HAS_USER_DATE: u16 = 1 << 2;
const HAS_SLIDE_NUMBER: u16 = 1 << 3;
const HAS_FOOTER: u16 = 1 << 5;
const ON: u16 = HAS_DATE | HAS_USER_DATE | HAS_SLIDE_NUMBER | HAS_FOOTER;
const TEXT: &str = "(F) Specialty Tracks and Promotions";

fn hf(instance: u16, flags: u16, footer: Option<&str>) -> Vec<u8> {
    let mut a = 0i16.to_le_bytes().to_vec();
    a.extend_from_slice(&flags.to_le_bytes());
    let mut kids = vec![atom(HEADERS_FOOTERS_ATOM, 0, &a)];
    kids.extend(footer.map(|f| atom(CSTRING, 2, &utf16(f))));
    container(HEADERS_FOOTERS, instance, &kids)
}

/// A shape whose text is `text` with a footer field at 0: a footer placeholder, or a plain text box.
fn star(spid: u32, ph: bool, text: &str) -> Vec<u8> {
    let mut kids = vec![fsp(if ph { 1 } else { 202 }, spid, 0xA00), anchor(4100, 2000, 3800, 4250)];
    if ph {
        kids.push(placeholder(0x09));
    }
    kids.push(text_box(4, text, &[atom(FOOTER_MC, 0, &0u32.to_le_bytes())]));
    container(rt::SP_CONTAINER, 0, &kids)
}

fn slide(shapes: &[Vec<u8>], hf_rec: Option<Vec<u8>>) -> Vec<u8> {
    let mut kids = vec![slide_atom(1, MASTER_ID, 0x7), drawing(None, shapes)];
    kids.extend(hf_rec);
    container(rt::SLIDE, 0, &kids)
}

fn import(master_shapes: &[Vec<u8>], slide_rec: Vec<u8>, doc_hf: Vec<u8>) -> Presentation {
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, master_with(master_shapes), slide_rec, &[doc_hf]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn text(s: &Shape) -> String {
    s.text
        .as_ref()
        .map(|t| t.paragraphs.iter().map(|p| p.runs.iter().map(|r| r.text.as_str()).collect::<String>()).collect::<Vec<_>>().join("\n"))
        .unwrap_or_default()
}

/// The slide's footer placeholder text (empty when it has none).
fn slide_footer(p: &Presentation) -> String {
    p.slides[0].shapes.iter().find(|s| s.ph_type() == Some(PhType::Footer)).map(text).unwrap_or_default()
}

#[test]
fn master_footer_placeholder_star_draws_footer_atom() {
    let p = import(&[star(1031, true, "*")], slide(&[], None), hf(3, ON, Some(TEXT)));
    assert_eq!(slide_footer(&p).trim(), TEXT);
}

#[test]
fn slide_footer_placeholder_star_draws_footer_atom() {
    let p = import(&[star(1031, true, "*")], slide(&[star(2060, true, "*")], None), hf(3, ON, Some(TEXT)));
    let t = slide_footer(&p);
    assert_eq!(t.trim(), TEXT);
    assert!(!t.contains('*'), "{t:?}");
}

#[test]
fn slide_footer_placeholder_star_draws_nothing_without_footer_atom() {
    let p = import(&[star(1031, true, "*")], slide(&[star(2060, true, "*")], None), hf(3, ON, None));
    assert_eq!(slide_footer(&p).trim(), "");
}

#[test]
fn slide_footer_placeholder_star_draws_nothing_with_footer_off() {
    let p = import(&[star(1031, true, "*")], slide(&[star(2060, true, "*")], None), hf(3, ON & !HAS_FOOTER, Some(TEXT)));
    let t = slide_footer(&p);
    assert!(!t.contains(TEXT) && !t.contains('*'), "{t:?}");
}

#[test]
fn slide_own_header_footer_settings_govern_the_field() {
    let p = import(&[], slide(&[star(2060, true, "*")], Some(hf(0, ON, Some("Own footer")))), hf(3, ON, Some(TEXT)));
    assert_eq!(slide_footer(&p).trim(), "Own footer");
    let p = import(&[], slide(&[star(2060, true, "*")], Some(hf(0, ON & !HAS_FOOTER, Some("Own footer")))), hf(3, ON, Some(TEXT)));
    assert!(!slide_footer(&p).contains("footer") && !slide_footer(&p).contains(TEXT));
}

fn master_text_box(flags: u16, footer: Option<&str>) -> String {
    let p = import(&[star(1040, false, "*\r")], slide(&[], None), hf(3, flags, footer));
    let boxes: Vec<String> = p.masters[0].shapes.iter().filter(|s| s.ph.is_none()).map(text).collect();
    assert!(boxes.iter().all(|t| !t.contains('*')), "{boxes:?}");
    boxes.concat()
}

#[test]
fn master_plain_text_box_star_draws_footer_atom() {
    assert!(master_text_box(ON, Some(TEXT)).contains(TEXT));
}

#[test]
fn master_plain_text_box_star_draws_nothing_without_footer_atom_or_footer_off() {
    assert!(!master_text_box(ON, None).contains(TEXT));
    assert!(!master_text_box(ON & !HAS_FOOTER, Some(TEXT)).contains(TEXT));
}

#[test]
fn slide_plain_text_box_star_draws_footer_atom() {
    let p = import(&[], slide(&[star(2061, false, "*\r")], None), hf(3, ON, Some(TEXT)));
    let all: String = p.slides[0].shapes.iter().filter(|s| s.ph.is_none()).map(text).collect();
    assert!(all.contains(TEXT) && !all.contains('*'), "{all:?}");
}
