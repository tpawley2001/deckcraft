//! Numbering and picture bullets of placeholder text stored in the slide list. PowerPoint 2000-2003
//! keeps that text's `StyleTextProp9Atom` (0x0FAC) in the document's "___PPT9" tag, inside an
//! `OutlineTextProps9Container` (0x0FAE) whose `OutlineTextPropsHeaderExAtom` (0x0FAF) names the
//! slide (`slideIdRef`), the outline text block (`rh.recInstance`, as `OutlineTextRefAtom` counts
//! them) and its text type ([MS-PPT] PP9DocBinaryTagExtension).
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::Bullet;

use super::{MASTER_ID, SLIDE_ID, anchor, drawing, fsp, placeholder, slide_atom, streams_with_outline, utf16};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::text::tests::{cf_bytes, pf_bytes};

const BODY: &str = "First\rSecond";

/// A shape-level / outline `StyleTextProp9` entry: PF9 (hasAutoNumber bit 25, scheme bit 24) + empty CF9 + empty SI.
fn prop9(has_auto: u16, scheme: u16, start: i16) -> Vec<u8> {
    let mut v = ((1u32 << 25) | (1u32 << 24)).to_le_bytes().to_vec();
    v.extend_from_slice(&has_auto.to_le_bytes());
    v.extend_from_slice(&scheme.to_le_bytes());
    v.extend_from_slice(&start.to_le_bytes());
    v.extend_from_slice(&0u32.to_le_bytes());
    v.extend_from_slice(&0u32.to_le_bytes());
    v
}

/// A "___PPT9" tag (ProgTags container) whose blob holds `records`.
fn ppt9_tags(records: &[Vec<u8>]) -> Vec<u8> {
    let blob = atom(0x138B, 0, &records.concat());
    let tag = container(0x138A, 0, &[atom(rt::CSTRING, 0, &utf16("___PPT9")), blob]);
    container(0x1388, 0, &[tag])
}

/// An `OutlineTextProps9Container` for block `index` of slide `slide_id` (text type `tx_type`).
fn outline9(index: u16, slide_id: u32, tx_type: u32, entries: &[Vec<u8>]) -> Vec<u8> {
    let mut head = slide_id.to_le_bytes().to_vec();
    head.extend_from_slice(&tx_type.to_le_bytes());
    container(0x0FAE, 0, &[atom(0x0FAF, index, &head), atom(0x0FAC, 0, &entries.concat())])
}

/// Slide-list block 0: a title.
fn title_block() -> Vec<Vec<u8>> {
    vec![atom(rt::TEXT_HEADER, 0, &0u32.to_le_bytes()), atom(rt::TEXT_CHARS, 0, &utf16("Title"))]
}

/// Slide-list block 1: a body with two bulleted paragraphs in one PF run.
fn body_block() -> Vec<Vec<u8>> {
    let n = BODY.encode_utf16().count() as u32 + 1;
    let mut style = vec![];
    style.extend_from_slice(&n.to_le_bytes());
    style.extend_from_slice(&0u16.to_le_bytes());
    style.extend_from_slice(&pf_bytes(0, true));
    style.extend_from_slice(&n.to_le_bytes());
    style.extend_from_slice(&cf_bytes(false, 0, 24, [0, 0, 0]));
    vec![atom(rt::TEXT_HEADER, 0, &1u32.to_le_bytes()), atom(rt::TEXT_CHARS, 0, &utf16(BODY)), atom(rt::STYLE_TEXT_PROP, 0, &style)]
}

fn outline_ref(index: u32) -> Vec<u8> {
    container(rt::CLIENT_TEXTBOX, 0, &[atom(rt::OUTLINE_TEXT_REF, 0, &index.to_le_bytes())])
}

/// Imports a deck whose slide has a title placeholder (outline block 0) and a body placeholder
/// (outline block 1); `doc9` = the document "___PPT9" tag's records (no tag when empty);
/// `shape9` = the body shape's own client-data StyleTextProp9 entries (none when empty).
fn import(doc9: &[Vec<u8>], shape9: &[Vec<u8>]) -> deckcraft_model::Presentation {
    let title = container(rt::SP_CONTAINER, 0, &[fsp(1, 2049, 0xA00), anchor(400, 500, 5260, 1200), placeholder(0x0D), outline_ref(0)]);
    let mut body_kids = vec![fsp(1, 2050, 0xA00), anchor(1400, 500, 5260, 4000)];
    if shape9.is_empty() {
        body_kids.push(placeholder(0x0E));
    } else {
        let tags = ppt9_tags(&[atom(0x0FAC, 0, &shape9.concat())]);
        body_kids.push(container(rt::CLIENT_DATA, 0, &[atom(rt::PLACEHOLDER_ATOM, 0, &[0, 0, 0, 0, 0x0E, 0, 0, 0]), tags]));
    }
    body_kids.push(outline_ref(1));
    let body = container(rt::SP_CONTAINER, 0, &body_kids);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[title, body])]);
    let outline = [title_block(), body_block()].concat();
    let doc_extra: Vec<Vec<u8>> = if doc9.is_empty() { vec![] } else { vec![container(0x07D0, 0, &[ppt9_tags(doc9)])] };
    let (cu, doc, pics) = streams_with_outline(0xE391_C05F, slide, &doc_extra, &outline);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn body_bullets(p: &deckcraft_model::Presentation) -> Vec<Bullet> {
    let body = p.slides[0].shapes.iter().find(|s| s.text.as_ref().is_some_and(|t| t.text().starts_with("First"))).unwrap();
    body.text.as_ref().unwrap().paragraphs.iter().map(|para| para.props.bullet.clone().unwrap_or(Bullet::None)).collect()
}

fn auto(scheme: &str, start_at: u32) -> Bullet {
    Bullet::AutoNum { scheme: scheme.into(), start_at }
}

#[test]
fn outline_body_takes_numbering_from_the_document_tag() {
    let p = import(&[outline9(1, SLIDE_ID, 1, &[prop9(1, 3, 3)])], &[]);
    assert_eq!(body_bullets(&p), vec![auto("arabicPeriod", 3), auto("arabicPeriod", 3)]);
}

#[test]
fn entry_for_another_slide_is_ignored() {
    let plain = body_bullets(&import(&[], &[]));
    assert!(!matches!(plain[0], Bullet::AutoNum { .. }), "without any tag the body is not numbered: {plain:?}");
    let p = import(&[outline9(1, SLIDE_ID + 7, 1, &[prop9(1, 3, 3)])], &[]);
    assert_eq!(body_bullets(&p), plain);
}

#[test]
fn entry_for_another_block_is_ignored() {
    let plain = body_bullets(&import(&[], &[]));
    let p = import(&[outline9(0, SLIDE_ID, 0, &[prop9(1, 3, 3)])], &[]);
    assert_eq!(body_bullets(&p), plain);
}

#[test]
fn shape_own_entries_win() {
    let p = import(&[outline9(1, SLIDE_ID, 1, &[prop9(1, 3, 3)])], &[prop9(1, 7, 1)]);
    assert_eq!(body_bullets(&p), vec![auto("romanUcPeriod", 1), auto("romanUcPeriod", 1)]);
}

#[rustfmt::skip]
#[path = "tests_outline_pp9_multi.rs"]
mod multi;
