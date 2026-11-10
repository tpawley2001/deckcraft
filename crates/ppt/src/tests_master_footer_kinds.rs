//! A .ppt main master that stores no date or footer placeholder (PlaceholderEnum 0x07 MasterDate,
//! 0x09 MasterFooter; [MS-PPT] 2.13.21) shows no date or footer on its slides, even when the
//! deck's `SlideHeadersFootersContainer` turns the footer on; PowerPoint still draws the slide
//! number when the master has a 0x08 MasterSlideNumber placeholder. A deleted placeholder shape
//! (FSP fDeleted) counts as absent. The converted master and its layouts keep only the footer
//! placeholders the .ppt master stores.
#![allow(clippy::unwrap_used)]

use deckcraft_model::PhType;

use super::{SLIDE_ID, MASTER_ID, anchor, drawing, fsp, le32, master_with, notes, placeholder, slide_atom, text_box, utf16};
use crate::doc::rt;
use crate::record::build::{atom, container};

const HEADERS_FOOTERS: u16 = 0x0FD9;
const HEADERS_FOOTERS_ATOM: u16 = 0x0FDA;
const CSTRING: u16 = 0x0FBA;
/// fHasSlideNumber | fHasFooter (no date).
const FLAGS: u16 = (1 << 3) | (1 << 5);

fn hf() -> Vec<u8> {
    let mut a = 0i16.to_le_bytes().to_vec();
    a.extend_from_slice(&FLAGS.to_le_bytes());
    container(HEADERS_FOOTERS, 3, &[atom(HEADERS_FOOTERS_ATOM, 0, &a), atom(CSTRING, 2, &utf16("Board meeting"))])
}

/// A master placeholder of PlaceholderEnum `kind`; `deleted` sets FSP fDeleted (0x8).
fn ph(spid: u32, kind: u8, deleted: bool, a: (i16, i16, i16, i16)) -> Vec<u8> {
    let flags = 0xA00 | if deleted { 0x8 } else { 0 };
    container(rt::SP_CONTAINER, 0, &[fsp(1, spid, flags), anchor(a.0, a.1, a.2, a.3), placeholder(kind), text_box(4, "*", &[])])
}

/// The master's footer-family placeholders: `kinds` lists (PlaceholderEnum, deleted).
fn footer_family(kinds: &[(u8, bool)]) -> Vec<Vec<u8>> {
    kinds
        .iter()
        .enumerate()
        .map(|(i, &(kind, deleted))| {
            let x = 300 + 2000 * i as i16;
            ph(1030 + i as u32, kind, deleted, (4100, x, x + 1500, 4250))
        })
        .collect()
}

/// One slide with a title and body on the main master; it stores no footer placeholders.
fn slide() -> Vec<u8> {
    let title = container(rt::SP_CONTAINER, 0, &[fsp(1, 2049, 0xA00), anchor(400, 400, 5300, 1000), placeholder(0x0D), text_box(0, "Agenda", &[])]);
    let body = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), anchor(1200, 400, 5300, 3800), placeholder(0x0E), text_box(1, "Budget", &[])]);
    container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[title, body])])
}

/// The whole file: a main master holding `kinds` footer placeholders, and one slide.
fn import(kinds: &[(u8, bool)]) -> deckcraft_model::Presentation {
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
            container(rt::SLIDE_LIST_WITH_TEXT, 1, &[persist(2, MASTER_ID)]),
            container(rt::SLIDE_LIST_WITH_TEXT, 0, &[persist(3, SLIDE_ID)]),
            container(rt::SLIDE_LIST_WITH_TEXT, 2, &[persist(4, SLIDE_ID + 1)]),
            hf(),
        ],
    );
    let master = master_with(&footer_family(kinds));
    let mut stream = vec![];
    let mut offsets = vec![];
    for part in [document, master, slide(), notes()] {
        offsets.push(stream.len() as u32);
        stream.extend_from_slice(&part);
    }
    let dir_at = stream.len() as u32;
    let mut dir = vec![1u32 | (4 << 20)];
    dir.extend_from_slice(&offsets);
    stream.extend_from_slice(&atom(rt::PERSIST_DIRECTORY, 0, &le32(&dir)));
    let edit_at = stream.len() as u32;
    let mut edit = le32(&[0, 0x0300_03F4, 0, dir_at, 1, 5]);
    edit.extend_from_slice(&[0; 4]);
    stream.extend_from_slice(&atom(rt::USER_EDIT, 0, &edit));
    let current_user = atom(rt::CURRENT_USER, 0, &le32(&[0x14, 0xE391_C05F, edit_at, 0, 0]));
    let bytes = crate::cfb::build(&[("Current User", &current_user), ("PowerPoint Document", &stream)]);
    crate::import(&bytes).unwrap()
}

/// Which of date, footer and slide number the one slide carries.
fn slide_footers(p: &deckcraft_model::Presentation) -> (bool, bool, bool) {
    assert_eq!(p.slides.len(), 1, "the deck has one slide");
    let has = |k: PhType| p.slides[0].shapes.iter().any(|s| s.ph_type() == Some(k));
    (has(PhType::Date), has(PhType::Footer), has(PhType::SlideNum))
}

/// Which of date, footer and slide number the converted master, and every one of its layouts, has.
fn master_footers(p: &deckcraft_model::Presentation) -> (bool, bool, bool) {
    assert_eq!(p.masters.len(), 1, "the deck has one master");
    let m = &p.masters[0];
    let kinds = |shapes: &[deckcraft_model::Shape]| {
        let has = |k: PhType| shapes.iter().any(|s| s.ph_type() == Some(k));
        (has(PhType::Date), has(PhType::Footer), has(PhType::SlideNum))
    };
    let own = kinds(&m.shapes);
    for l in &m.layouts {
        let lk = kinds(&l.shapes);
        // A layout never has a footer placeholder its master lacks.
        assert!(!(lk.0 && !own.0) && !(lk.1 && !own.1) && !(lk.2 && !own.2), "layout {:?} has {lk:?}, master {own:?}", l.name);
    }
    own
}

#[test]
fn a_master_with_all_three_keeps_footer_and_number() {
    let p = import(&[(0x07, false), (0x09, false), (0x08, false)]);
    assert_eq!(slide_footers(&p), (false, true, true));
    assert_eq!(master_footers(&p), (true, true, true));
}

#[test]
fn a_master_with_only_a_slide_number_shows_no_footer() {
    let p = import(&[(0x08, false)]);
    assert_eq!(slide_footers(&p), (false, false, true));
    assert_eq!(master_footers(&p), (false, false, true));
}

#[test]
fn a_master_without_footer_placeholders_shows_none() {
    let p = import(&[]);
    assert_eq!(slide_footers(&p), (false, false, false));
    assert_eq!(master_footers(&p), (false, false, false));
}

#[test]
fn a_deleted_footer_placeholder_counts_as_absent() {
    let p = import(&[(0x07, false), (0x09, true), (0x08, false)]);
    assert_eq!(slide_footers(&p), (false, false, true));
    assert_eq!(master_footers(&p), (true, false, true));
}

#[test]
fn the_footer_text_still_reaches_the_deck_settings() {
    let p = import(&[(0x08, false)]);
    // Only which placeholders exist changes; the deck's header/footer settings stay as stored.
    assert_eq!(p.header_footer.footer_text, "Board meeting");
    assert!(p.header_footer.footer);
}
