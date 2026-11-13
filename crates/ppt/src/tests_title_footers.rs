//! .ppt title slides and the date, footer and slide number: `DocumentAtom.fOmitTitlePlace`
//! ([MS-PPT] 2.4.2, "don't show on title slide") hides them on slides that follow a title master,
//! and a title master without a date / footer / slide-number placeholder (PlaceholderEnum 0x07,
//! 0x09, 0x08) shows none on its slides. Slides on the main master are unaffected.
#![allow(clippy::unwrap_used)]

use deckcraft_model::PhType;

use super::{MASTER_ID, SLIDE_ID, anchor, drawing, fsp, le32, master_with, notes, placeholder, slide_atom, text_box, utf16};
use crate::doc::rt;
use crate::record::build::{atom, container};

const HEADERS_FOOTERS: u16 = 0x0FD9;
const HEADERS_FOOTERS_ATOM: u16 = 0x0FDA;
const CSTRING: u16 = 0x0FBA;
/// fHasSlideNumber | fHasFooter (no date).
const FLAGS: u16 = (1 << 3) | (1 << 5);
const TITLE_MASTER_ID: u32 = MASTER_ID + 1;

fn hf() -> Vec<u8> {
    let mut a = 0i16.to_le_bytes().to_vec();
    a.extend_from_slice(&FLAGS.to_le_bytes());
    container(HEADERS_FOOTERS, 3, &[atom(HEADERS_FOOTERS_ATOM, 0, &a), atom(CSTRING, 2, &utf16("Quarterly review"))])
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

fn footer_family(first: u32) -> Vec<Vec<u8>> {
    vec![
        ph(first, 0x07, (4100, 300, 1500, 4250)),
        ph(first + 1, 0x09, (4100, 3500, 5400, 4250)),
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

/// The whole file: main master (with date, footer and slide number), title master, one slide.
fn import(omit_title_place: bool, title_master_footers: bool, slide_master: u32) -> deckcraft_model::Presentation {
    let mut doc_atom = le32(&[5760, 4320, 4320, 5760, 1, 2, 0, 0]);
    doc_atom.extend_from_slice(&1u16.to_le_bytes());
    doc_atom.resize(40, 0);
    doc_atom[37] = u8::from(omit_title_place);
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
    let master = master_with(&footer_family(1030));
    let mut stream = vec![];
    let mut offsets = vec![];
    for part in [document, master, slide_on(slide_master), notes(), title_master(title_master_footers)] {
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

/// Which of date, footer and slide number the one slide carries.
fn footers(p: &deckcraft_model::Presentation) -> (bool, bool, bool) {
    assert_eq!(p.slides.len(), 1, "the deck has one slide");
    let has = |k: PhType| p.slides[0].shapes.iter().any(|s| s.ph_type() == Some(k));
    (has(PhType::Date), has(PhType::Footer), has(PhType::SlideNum))
}

#[test]
fn omit_title_place_hides_footer_and_number_on_a_title_slide() {
    assert_eq!(footers(&import(true, true, TITLE_MASTER_ID)), (false, false, false));
}

#[test]
fn a_title_slide_shows_footer_and_number_when_not_omitted() {
    assert_eq!(footers(&import(false, true, TITLE_MASTER_ID)), (false, true, true));
}

#[test]
fn a_title_master_without_footer_placeholders_shows_none() {
    assert_eq!(footers(&import(false, false, TITLE_MASTER_ID)), (false, false, false));
}

#[test]
fn omit_title_place_leaves_main_master_slides_alone() {
    assert_eq!(footers(&import(true, true, MASTER_ID)), (false, true, true));
}

#[test]
fn the_document_atom_reads_omit_title_place() {
    let p = import(true, true, MASTER_ID);
    // The flag only changes which placeholders slides get; the deck itself still converts whole.
    assert_eq!(p.header_footer.footer_text, "Quarterly review");
    assert!(p.header_footer.slide_number);
}
