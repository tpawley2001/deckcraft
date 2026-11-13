//! .ppt date / footer / slide number per slide, as PowerPoint draws them:
//! A. a slide with `SlideAtom.slideFlags.fMasterObjects` = 0 ([MS-PPT] 2.4.5, "omit background graphics
//!    from master") shows none of them;
//! B. with `DocumentAtom.fOmitTitlePlace` ([MS-PPT] 2.4.2) a slide whose `SlideAtom.geom` is
//!    `SL_TitleSlide` (0) shows none of them even when it follows the main master;
//! C. a main-master date placeholder holding only whitespace doesn't replace the stored user date.
//! Measured on PowerPoint's PDF export of real decks (7462f09fec, 7d9d3cebc6, 5f0fb9a3a0).
#![allow(clippy::unwrap_used)]

use deckcraft_model::PhType;

use super::{MASTER_ID, SLIDE_ID, anchor, drawing, fsp, le32, master_with, notes, placeholder, slide_atom, text_box, utf16};
use crate::doc::rt;
use crate::record::build::{atom, container};

const HEADERS_FOOTERS: u16 = 0x0FD9;
const HEADERS_FOOTERS_ATOM: u16 = 0x0FDA;
const CSTRING: u16 = 0x0FBA;
/// fHasSlideNumber | fHasFooter.
const NUM_FOOTER: u16 = (1 << 3) | (1 << 5);
/// fHasDate | fHasUserDate | fHasSlideNumber | fHasFooter.
const USER_DATE: u16 = 1 | (1 << 2) | (1 << 3) | (1 << 5);

fn hf(flags: u16) -> Vec<u8> {
    let mut a = 0i16.to_le_bytes().to_vec();
    a.extend_from_slice(&flags.to_le_bytes());
    container(
        HEADERS_FOOTERS,
        3,
        &[atom(HEADERS_FOOTERS_ATOM, 0, &a), atom(CSTRING, 0, &utf16("15. June 2004")), atom(CSTRING, 2, &utf16("Quarterly review"))],
    )
}

fn ph_field(kind: u8) -> Vec<Vec<u8>> {
    let rec = match kind {
        0x07 => rt::GENERIC_DATE_MC,
        0x08 => rt::SLIDE_NUMBER_MC,
        0x09 => rt::FOOTER_MC,
        _ => return vec![],
    };
    vec![atom(rec, 0, &0u32.to_le_bytes())]
}

/// A master placeholder of `kind` holding `text`; "*" carries the matching field record.
fn ph(spid: u32, kind: u8, a: (i16, i16, i16, i16), text: &str) -> Vec<u8> {
    let fields = if text == "*" { ph_field(kind) } else { vec![] };
    container(rt::SP_CONTAINER, 0, &[fsp(1, spid, 0xA00), anchor(a.0, a.1, a.2, a.3), placeholder(kind), text_box(4, text, &fields)])
}

fn footer_family(date_text: &str) -> Vec<Vec<u8>> {
    vec![
        ph(1030, 0x07, (4100, 300, 1500, 4250), date_text),
        ph(1031, 0x09, (4100, 3500, 5400, 4250), "*"),
        ph(1032, 0x08, (4100, 5450, 5700, 4250), "*"),
    ]
}

/// One slide on the main master with the given layout (`geom`) and slide flags.
fn slide(geom: u32, flags: u16) -> Vec<u8> {
    let title = container(rt::SP_CONTAINER, 0, &[fsp(1, 2049, 0xA00), anchor(1000, 400, 5300, 2000), placeholder(0x0F), text_box(6, "Annual report", &[])]);
    container(rt::SLIDE, 0, &[slide_atom(geom, MASTER_ID, flags), drawing(None, &[title])])
}

struct Deck {
    omit_title_place: bool,
    geom: u32,
    slide_flags: u16,
    hf_flags: u16,
    master_date_text: &'static str,
}

const BASE: Deck = Deck { omit_title_place: false, geom: 1, slide_flags: 0x7, hf_flags: NUM_FOOTER, master_date_text: "*" };

fn import(d: &Deck) -> deckcraft_model::Presentation {
    let mut doc_atom = le32(&[5760, 4320, 4320, 5760, 1, 2, 0, 0]);
    doc_atom.extend_from_slice(&1u16.to_le_bytes());
    doc_atom.resize(40, 0);
    doc_atom[37] = u8::from(d.omit_title_place);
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
            hf(d.hf_flags),
        ],
    );
    let master = master_with(&footer_family(d.master_date_text));
    let mut stream = vec![];
    let mut offsets = vec![];
    for part in [document, master, slide(d.geom, d.slide_flags), notes()] {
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
fn footers(p: &deckcraft_model::Presentation) -> (bool, bool, bool) {
    assert_eq!(p.slides.len(), 1, "the deck has one slide");
    let has = |k: PhType| p.slides[0].shapes.iter().any(|s| s.ph_type() == Some(k));
    (has(PhType::Date), has(PhType::Footer), has(PhType::SlideNum))
}

fn date_text(p: &deckcraft_model::Presentation) -> String {
    let s = p.slides[0].shapes.iter().find(|s| s.ph_type() == Some(PhType::Date)).expect("a date placeholder");
    s.text.as_ref().unwrap().paragraphs.iter().flat_map(|p| p.runs.iter()).map(|r| r.text.as_str()).collect()
}

#[test]
fn guard_a_normal_slide_shows_footer_and_number() {
    assert_eq!(footers(&import(&BASE)), (false, true, true));
}

#[test]
fn a_slide_hiding_master_graphics_shows_no_footers() {
    // slideFlags 0x6: follows the master's scheme and background, not its objects (7462f09fec).
    assert_eq!(footers(&import(&Deck { slide_flags: 0x6, ..BASE })), (false, false, false));
}

#[test]
fn a_slide_hiding_master_graphics_shows_no_user_date_either() {
    assert_eq!(footers(&import(&Deck { slide_flags: 0x2, hf_flags: USER_DATE, ..BASE })), (false, false, false));
}

#[test]
fn omit_title_place_hides_footers_on_a_title_layout_slide_of_the_main_master() {
    // geom 0 = SL_TitleSlide on the main master (7d9d3cebc6 slides 1, 5, 6, 9).
    assert_eq!(footers(&import(&Deck { omit_title_place: true, geom: 0, ..BASE })), (false, false, false));
}

#[test]
fn guard_omit_title_place_keeps_footers_on_other_layouts() {
    // geom 1 (title + body) and 16 keep their slide number (7d9d3cebc6 slides 2-4, 7, 8).
    assert_eq!(footers(&import(&Deck { omit_title_place: true, geom: 1, ..BASE })), (false, true, true));
    assert_eq!(footers(&import(&Deck { omit_title_place: true, geom: 16, ..BASE })), (false, true, true));
}

#[test]
fn guard_a_title_layout_slide_keeps_footers_without_omit_title_place() {
    assert_eq!(footers(&import(&Deck { geom: 0, ..BASE })), (false, true, true));
}

#[test]
fn a_whitespace_master_date_keeps_the_stored_user_date() {
    // 5f0fb9a3a0: the master's date box holds a space; PowerPoint draws "15. June 2004".
    let p = import(&Deck { hf_flags: USER_DATE, master_date_text: " ", ..BASE });
    assert_eq!(footers(&p).0, true);
    assert_eq!(date_text(&p).trim(), "15. June 2004");
}
