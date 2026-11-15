//! A .ppt main master can reuse its MasterDate placeholder (PlaceholderEnum 0x07, [MS-PPT] 2.13.21)
//! for a slide number caption: "Slide *" whose "*" is a SlideNumberMCAtom (0x0FD8, [MS-PPT] 2.13.25)
//! rather than a date metacharacter. PowerPoint draws that box on every slide as the master's text
//! with the field filled in ("Slide 2", "Slide 3", ...; measured from Microsoft 365 PowerPoint PDFs
//! of two govdocs1 decks, header/footer flags 0x25), whatever the automatic or fixed date setting.

#![allow(clippy::unwrap_used)]

use deckcraft_model::PhType;
use deckcraft_model::text::RunKind;

use super::{MASTER_ID, SLIDE_ID, anchor, drawing, fsp, le32, master_with, notes, placeholder, slide_atom, text_box, utf16};
use crate::doc::rt;
use crate::record::build::{atom, container};

const HEADERS_FOOTERS: u16 = 0x0FD9;
const HEADERS_FOOTERS_ATOM: u16 = 0x0FDA;
const GENERIC_DATE_MC: u16 = 0x0FF8;
const SLIDE_NUMBER_MC: u16 = 0x0FD8;

/// The deck's slide Header & Footer settings: `flags`, plus a UserDateAtom when `user_date` is given.
fn hf(flags: u16, user_date: Option<&str>) -> Vec<u8> {
    let mut a = 0i16.to_le_bytes().to_vec();
    a.extend_from_slice(&flags.to_le_bytes());
    let mut kids = vec![atom(HEADERS_FOOTERS_ATOM, 0, &a)];
    if let Some(t) = user_date {
        kids.push(atom(rt::CSTRING, 0, &utf16(t)));
    }
    container(HEADERS_FOOTERS, 3, &kids)
}

/// A master placeholder of PlaceholderEnum `kind` holding the ClientTextbox `textbox`.
fn ph(spid: u32, kind: u8, textbox: Vec<u8>) -> Vec<u8> {
    let x = 300 + 2000 * (spid as i16 - 1030);
    container(rt::SP_CONTAINER, 0, &[fsp(1, spid, 0xA00), anchor(4100, x, x + 1500, 4250), placeholder(kind), textbox])
}

/// "*" whose star is a GenericDateMCAtom (position 0).
fn star() -> Vec<u8> {
    text_box(4, "*", &[atom(GENERIC_DATE_MC, 0, &0u32.to_le_bytes())])
}

/// The corpus deck's master date box: literal "3/25/99", no field.
fn literal() -> Vec<u8> {
    text_box(4, "3/25/99", &[])
}

/// "Slide *" whose star is a SlideNumberMCAtom (position 6).
fn slide_star() -> Vec<u8> {
    text_box(4, "Slide *", &[atom(SLIDE_NUMBER_MC, 0, &6u32.to_le_bytes())])
}

/// "*" whose star is a SlideNumberMCAtom (position 0).
fn star_number() -> Vec<u8> {
    text_box(4, "*", &[atom(SLIDE_NUMBER_MC, 0, &0u32.to_le_bytes())])
}

fn slide() -> Vec<u8> {
    let title = container(rt::SP_CONTAINER, 0, &[fsp(1, 2049, 0xA00), anchor(400, 400, 5300, 1000), placeholder(0x0D), text_box(0, "Agenda", &[])]);
    let body = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), anchor(1200, 400, 5300, 3800), placeholder(0x0E), text_box(1, "Budget", &[])]);
    container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[title, body])])
}

/// The whole file: a main master with date box `date`, footer and slide number, and one slide.
fn import(date: Vec<u8>, flags: u16, user_date: Option<&str>) -> deckcraft_model::Presentation {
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
            hf(flags, user_date),
        ],
    );
    let master = master_with(&[date, ph(1031, 0x09, star()), ph(1032, 0x08, star_number())]);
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

/// The slide's date shape, if any: its text, whether it holds a slide number field, a date field.
fn slide_date(p: &deckcraft_model::Presentation) -> Option<(String, bool, bool)> {
    assert_eq!(p.slides.len(), 1, "the deck has one slide");
    let s = p.slides[0].shapes.iter().find(|s| s.ph_type() == Some(PhType::Date))?;
    let t = s.text.as_ref();
    let has = |pre: &str| {
        t.is_some_and(|t| t.paragraphs.iter().flat_map(|p| &p.runs).any(|r| matches!(&r.kind, RunKind::Field { field } if field.starts_with(pre))))
    };
    Some((t.map(|t| t.text()).unwrap_or_default(), has("slidenum"), has("datetime")))
}

#[test]
fn a_master_date_box_with_a_slide_number_field_draws_the_number_under_a_fixed_date() {
    let date = slide_date(&import(ph(1030, 0x07, slide_star()), 0x25, None));
    assert_eq!(date, Some(("Slide 1".to_string(), true, false)), "the master's text with the slide number filled in");
}

#[test]
fn a_master_date_box_with_a_slide_number_field_draws_the_number_under_an_automatic_date() {
    let date = slide_date(&import(ph(1030, 0x07, slide_star()), 0x23, None));
    assert_eq!(date, Some(("Slide 1".to_string(), true, false)), "the master's text with the slide number filled in");
}

#[test]
fn a_master_date_field_still_draws_a_live_date() {
    let (_, number, date) = slide_date(&import(ph(1030, 0x07, star()), 0x23, None)).expect("date shape on the slide");
    assert!(date && !number, "the slide's date box holds a date field");
}

#[test]
fn a_literal_master_date_is_unchanged() {
    let date = slide_date(&import(ph(1030, 0x07, literal()), 0x23, None));
    assert_eq!(date, Some(("3/25/99".to_string(), false, false)));
}
