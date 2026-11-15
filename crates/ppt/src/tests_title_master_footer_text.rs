//! A .ppt deck whose main master footer box (PlaceholderEnum 0x09, [MS-PPT] 2.13.21) holds a
//! FooterMCAtom (RT_FooterMetaCharAtom, 0x0FFA) plus literal text, whose title master
//! footer box holds only the FooterMC "*", and whose SlideHeadersFootersContainer turns the footer on
//! but stores NO FooterAtom (CString recInstance 2). PowerPoint draws the main master's literal text on
//! main-master slides, and NOTHING in the footer of title slides: the title master's footer field has
//! no FooterAtom text to show, and the main master's literal text belongs to the main master's box only.
//! Measured: Microsoft 365 PowerPoint PDFs of 8 govdocs1 decks with this shape (page 1 = title slide,
//! no footer text; page 2 = main-master slide with the literal footer).
#![allow(clippy::unwrap_used)]

use deckcraft_model::PhType;

use super::{MASTER_ID, SLIDE_ID, anchor, drawing, fsp, le32, master_with, notes, placeholder, slide_atom, text_box, utf16};
use crate::doc::rt;
use crate::record::build::{atom, container};

const LITERAL: &str = "1999 SCIGN Annual Meeting";
const HEADERS_FOOTERS: u16 = 0x0FD9;
const HEADERS_FOOTERS_ATOM: u16 = 0x0FDA;
/// fHasSlideNumber | fHasFooter (no date). No FooterAtom: the dialog's footer text box was never filled.
const FLAGS: u16 = (1 << 3) | (1 << 5);
const TITLE_MASTER_ID: u32 = MASTER_ID + 1;

fn hf() -> Vec<u8> {
    let mut a = 0i16.to_le_bytes().to_vec();
    a.extend_from_slice(&FLAGS.to_le_bytes());
    container(HEADERS_FOOTERS, 3, &[atom(HEADERS_FOOTERS_ATOM, 0, &a)])
}

fn ph(spid: u32, kind: u8, a: (i16, i16, i16, i16)) -> Vec<u8> {
    container(rt::SP_CONTAINER, 0, &[fsp(1, spid, 0xA00), anchor(a.0, a.1, a.2, a.3), placeholder(kind), text_box(4, "*", &ph_field(kind))])
}

/// The field record PowerPoint stores for the "*" of a master placeholder of `kind`: date, footer or
/// slide number at character 0.
fn ph_field(kind: u8) -> Vec<Vec<u8>> {
    let rec = match kind {
        0x07 => rt::GENERIC_DATE_MC,
        0x08 => rt::SLIDE_NUMBER_MC,
        0x09 => rt::FOOTER_MC,
        _ => return vec![],
    };
    vec![atom(rec, 0, &0u32.to_le_bytes())]
}

/// The corpus deck's main-master footer box: a FooterMCAtom "*" at character 0, then literal text.
fn literal_footer(spid: u32) -> Vec<u8> {
    let text = format!("*{LITERAL}");
    container(
        rt::SP_CONTAINER,
        0,
        &[fsp(1, spid, 0xA00), anchor(4100, 1500, 5400, 4250), placeholder(0x09), text_box(4, &text, &ph_field(0x09))],
    )
}

fn footer_family(first: u32) -> Vec<Vec<u8>> {
    footer_family_with(first, ph(first + 1, 0x09, (4100, 3500, 5400, 4250)))
}

fn footer_family_with(first: u32, footer: Vec<u8>) -> Vec<Vec<u8>> {
    vec![
        ph(first, 0x07, (4100, 300, 1500, 4250)),
        footer,
        ph(first + 2, 0x08, (4100, 5450, 5700, 4250)),
    ]
}

/// A title master (a `SlideContainer` in the master list) following the main master.
fn title_master(with_footers: bool) -> Vec<u8> {
    let mut shapes = vec![ph(1100, 0x03, (1000, 400, 5300, 2000)), ph(1101, 0x04, (2200, 900, 4800, 3000))];
    if with_footers {
        shapes.extend(footer_family(1102));
    }
    container(rt::SLIDE, 0, &[slide_atom(2, MASTER_ID, 0), drawing(None, &shapes)])
}

/// One slide with a centred title and subtitle on the given master.
fn slide_on(master_id: u32) -> Vec<u8> {
    let title = container(rt::SP_CONTAINER, 0, &[fsp(1, 2049, 0xA00), anchor(1000, 400, 5300, 2000), placeholder(0x0F), text_box(6, "Annual report", &[])]);
    let sub = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), anchor(2200, 900, 4800, 3000), placeholder(0x10), text_box(5, "2026", &[])]);
    let geom = if master_id == TITLE_MASTER_ID { 0 } else { 1 };
    container(rt::SLIDE, 0, &[slide_atom(geom, master_id, 0x7), drawing(None, &[title, sub])])
}

/// The whole file: main master (date, footer with literal text, slide number), a title master whose
/// footer box is only the FooterMC "*", and one slide on `slide_master`.
fn import(slide_master: u32) -> deckcraft_model::Presentation {
    let mut doc_atom = le32(&[5760, 4320, 4320, 5760, 1, 2, 0, 0]);
    doc_atom.extend_from_slice(&1u16.to_le_bytes());
    doc_atom.resize(40, 0);
    let mut font = utf16("Arial");
    font.resize(68, 0);
    let persist = |id: u32, slide_id: u32| atom(rt::SLIDE_PERSIST_ATOM, 0, &le32(&[id, 0, 0, slide_id, 0]));
    let document = container(
        rt::DOCUMENT,
        0,
        &[
            atom(rt::DOCUMENT_ATOM, 0, &doc_atom),
            container(rt::ENVIRONMENT, 0, &[container(rt::FONT_COLLECTION, 0, &[atom(rt::FONT_ENTITY, 0, &font)])]),
            container(rt::SLIDE_LIST_WITH_TEXT, 1, &[persist(2, MASTER_ID), persist(5, TITLE_MASTER_ID)]),
            container(rt::SLIDE_LIST_WITH_TEXT, 0, &[persist(3, SLIDE_ID)]),
            container(rt::SLIDE_LIST_WITH_TEXT, 2, &[persist(4, SLIDE_ID + 1)]),
            hf(),
        ],
    );
    let master = master_with(&footer_family_with(1030, literal_footer(1031)));
    let mut stream = vec![];
    let mut offsets = vec![];
    for part in [document, master, slide_on(slide_master), notes(), title_master(true)] {
        offsets.push(stream.len() as u32);
        stream.extend_from_slice(&part);
    }
    let dir_at = stream.len() as u32;
    let mut dir = vec![1u32 | (5 << 20)];
    dir.extend_from_slice(&offsets);
    stream.extend_from_slice(&atom(rt::PERSIST_DIRECTORY, 0, &le32(&dir)));
    let edit_at = stream.len() as u32;
    let mut edit = le32(&[0, 0x0300_03F4, 0, dir_at, 1, 6]);
    edit.extend_from_slice(&[0; 4]);
    stream.extend_from_slice(&atom(rt::USER_EDIT, 0, &edit));
    let current_user = atom(rt::CURRENT_USER, 0, &le32(&[0x14, 0xE391_C05F, edit_at, 0, 0]));
    let bytes = crate::cfb::build(&[("Current User", &current_user), ("PowerPoint Document", &stream)]);
    crate::import(&bytes).unwrap()
}

/// The text the one slide's footer shape draws (empty when it has no footer shape).
fn footer_text(p: &deckcraft_model::Presentation) -> String {
    assert_eq!(p.slides.len(), 1, "the deck has one slide");
    p.slides[0]
        .shapes
        .iter()
        .filter(|s| s.ph_type() == Some(PhType::Footer))
        .filter_map(|s| s.text.as_ref())
        .map(|t| t.text())
        .collect::<String>()
}

#[test]
fn a_title_slide_draws_no_footer_without_a_footer_atom() {
    let text = footer_text(&import(TITLE_MASTER_ID));
    assert!(text.trim().is_empty(), "title slide footer must be empty, got {text:?}");
}

#[test]
fn a_main_master_slide_keeps_the_master_literal_footer() {
    let text = footer_text(&import(MASTER_ID));
    assert!(text.contains(LITERAL), "main-master slide footer should show the master text, got {text:?}");
}
