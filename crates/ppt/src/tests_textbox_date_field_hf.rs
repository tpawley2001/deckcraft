//! A .ppt text box that is not a placeholder can hold a date field (`DateTimeMCAtom` 0x0FF7 /
//! `GenericDateMCAtom` 0x0FF8, [MS-PPT] 2.13.24 / 2.13.27). PowerPoint draws it from the governing
//! `HeadersFootersAtom` ([MS-PPT] 2.4.15.2), as it does a date placeholder: nothing when fHasDate is
//! off, the `UserDateAtom` text when a fixed date is chosen, today's date otherwise (observed in
//! PowerPoint's PDF export of two govdocs decks).
#![allow(clippy::unwrap_used)]

use deckcraft_model::PhType;
use deckcraft_model::text::{RunKind, TextBody};

use super::{MASTER_ID, SLIDE_ID, anchor, drawing, fsp, le32, master_with, notes, placeholder, slide_atom, text_box, utf16};
use crate::doc::rt;
use crate::record::build::{atom, container};

const HEADERS_FOOTERS: u16 = 0x0FD9;
const HEADERS_FOOTERS_ATOM: u16 = 0x0FDA;
const CSTRING: u16 = 0x0FBA;
const DATETIME_MC: u16 = 0x0FF7;
const GENERIC_DATE_MC: u16 = 0x0FF8;

/// The document's slide `HeadersFootersContainer` with `flags` and, when given, a `UserDateAtom`.
fn hf(flags: u16, user_date: Option<&str>) -> Vec<u8> {
    let mut a = 0i16.to_le_bytes().to_vec();
    a.extend_from_slice(&flags.to_le_bytes());
    let mut kids = vec![atom(HEADERS_FOOTERS_ATOM, 0, &a)];
    kids.extend(user_date.map(|t| atom(CSTRING, 0, &utf16(t))));
    container(HEADERS_FOOTERS, 3, &kids)
}

/// A plain (non-placeholder) text box holding `text`, with the date field atom `field` at `at`.
fn plain_box(spid: u32, text: &str, field: u16, at: u32) -> Vec<u8> {
    let mut mc = at.to_le_bytes().to_vec();
    mc.extend_from_slice(&[0; 4]);
    container(rt::SP_CONTAINER, 0, &[fsp(202, spid, 0xA00), anchor(4000, 300, 1800, 4250), text_box(4, text, &[atom(field, 0, &mc)])])
}

fn slide(extra: Option<Vec<u8>>) -> Vec<u8> {
    let title = container(rt::SP_CONTAINER, 0, &[fsp(1, 2049, 0xA00), anchor(400, 400, 5300, 1000), placeholder(0x0D), text_box(0, "Agenda", &[])]);
    let mut shapes = vec![title];
    shapes.extend(extra);
    container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &shapes)])
}

/// The whole file: a master with `master_extra` shapes, one slide with `slide_extra`, and the
/// document's slide Header & Footer settings `hf`.
fn import(hf: Vec<u8>, master_extra: Vec<Vec<u8>>, slide_extra: Option<Vec<u8>>) -> deckcraft_model::Presentation {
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
            hf,
        ],
    );
    let master = master_with(&master_extra);
    let mut stream = vec![];
    let mut offsets = vec![];
    for part in [document, master, slide(slide_extra), notes()] {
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

fn has_date_field(t: &TextBody) -> bool {
    t.paragraphs.iter().flat_map(|p| &p.runs).any(|r| matches!(&r.kind, RunKind::Field { field } if field.starts_with("datetime")))
}

/// The text body of the shape named by its non-placeholder text box, among `shapes`.
fn plain_text(shapes: &[deckcraft_model::Shape]) -> &TextBody {
    shapes.iter().filter(|s| s.ph.is_none()).filter_map(|s| s.text.as_ref()).next_back().expect("plain text box")
}

#[test]
fn a_master_text_box_date_draws_nothing_when_the_date_is_off() {
    // fHasUserDate | fHasSlideNumber | fHasFooter, no fHasDate, no UserDateAtom.
    let p = import(hf(0b10_1100, None), vec![plain_box(1040, "*", GENERIC_DATE_MC, 0)], None);
    let t = plain_text(&p.masters[0].shapes);
    assert!(!has_date_field(t), "no date field on the master");
    assert_eq!(t.text().trim(), "");
    // The slide draws no date of its own either.
    assert!(!p.slides[0].shapes.iter().filter_map(|s| s.text.as_ref()).any(has_date_field));
}

#[test]
fn a_slide_text_box_date_draws_the_fixed_date() {
    let p = import(hf(0b10_1101, Some("Lvl II")), vec![], Some(plain_box(2060, "Date: *", DATETIME_MC, 6)));
    let t = plain_text(&p.slides[0].shapes);
    assert!(!has_date_field(t), "the fixed date is plain text");
    assert_eq!(t.text(), "Date: Lvl II");
}

#[test]
fn a_text_box_date_stays_today_when_the_date_is_automatic() {
    // fHasDate | fHasTodayDate.
    let p = import(hf(0b11, None), vec![plain_box(1040, "*", GENERIC_DATE_MC, 0)], Some(plain_box(2060, "Date: *", DATETIME_MC, 6)));
    assert!(has_date_field(plain_text(&p.masters[0].shapes)), "master keeps its live date");
    assert!(has_date_field(plain_text(&p.slides[0].shapes)), "slide keeps its live date");
}

#[test]
fn a_date_placeholder_is_unchanged() {
    // A master date placeholder holding a date field, date on with today's date: the slide's date
    // box still draws today's date.
    let date = container(
        rt::SP_CONTAINER,
        0,
        &[fsp(1, 1030, 0xA00), anchor(4100, 300, 1800, 4250), placeholder(0x07), text_box(4, "*", &[atom(GENERIC_DATE_MC, 0, &0u32.to_le_bytes())])],
    );
    let p = import(hf(0b10_1011, None), vec![date], None);
    let s = p.slides[0].shapes.iter().find(|s| s.ph_type() == Some(PhType::Date)).expect("slide date box");
    assert!(s.text.as_ref().is_some_and(has_date_field));
}
