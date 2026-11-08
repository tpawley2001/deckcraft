//! Header & Footer settings from the document's `SlideHeadersFootersContainer` (RT_HeadersFooters
//! 0x0FD9, instance 3) and its `HeadersFootersAtom` (0x0FDA), `UserDateAtom` and `FooterAtom` ([MS-PPT] 2.4.15).
#![allow(clippy::unwrap_used)]

use super::{slide, streams_with, utf16};
use crate::record::build::{atom, container};

const HEADERS_FOOTERS: u16 = 0x0FD9;
const HEADERS_FOOTERS_ATOM: u16 = 0x0FDA;
const CSTRING: u16 = 0x0FBA;

const HAS_DATE: u16 = 1 << 0;
const HAS_USER_DATE: u16 = 1 << 2;
const HAS_SLIDE_NUMBER: u16 = 1 << 3;
const HAS_FOOTER: u16 = 1 << 5;

fn hf(instance: u16, flags: u16, footer: Option<&str>, user_date: Option<&str>) -> Vec<u8> {
    let mut a = 0i16.to_le_bytes().to_vec();
    a.extend_from_slice(&flags.to_le_bytes());
    let mut kids = vec![atom(HEADERS_FOOTERS_ATOM, 0, &a)];
    kids.extend(user_date.map(|d| atom(CSTRING, 0, &utf16(d))));
    kids.extend(footer.map(|f| atom(CSTRING, 2, &utf16(f))));
    container(HEADERS_FOOTERS, instance, &kids)
}

fn import(doc_extra: &[Vec<u8>]) -> deckcraft_model::Presentation {
    let (cu, doc, pics) = streams_with(0xE391_C05F, slide(), doc_extra);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// Guard: no header/footer records, no header/footer settings.
#[test]
fn without_records_nothing_is_shown() {
    let p = import(&[]);
    assert_eq!(p.header_footer, deckcraft_model::HeaderFooter::default());
}

#[test]
fn slide_footer_settings_are_read() {
    let p = import(&[hf(3, HAS_DATE | HAS_USER_DATE | HAS_SLIDE_NUMBER | HAS_FOOTER, Some("Quarterly review"), Some("1 March 2001"))]);
    let h = &p.header_footer;
    assert!(h.date && h.slide_number && h.footer && !h.header, "{h:?}");
    assert_eq!(h.footer_text, "Quarterly review");
    assert_eq!(h.date_text, "1 March 2001");
    let m = p.masters[0].header_footer.unwrap();
    assert_eq!((m.date, m.slide_number, m.footer), (Some(true), Some(true), Some(true)));
}

/// An automatic date (fHasUserDate off) leaves the fixed date empty even if a UserDateAtom is present;
/// flags that are off stay off.
#[test]
fn automatic_date_and_hidden_parts() {
    let p = import(&[hf(3, HAS_DATE, Some("kept text"), Some("2 April 2002"))]);
    let h = &p.header_footer;
    assert!(h.date && !h.slide_number && !h.footer, "{h:?}");
    assert_eq!(h.date_text, "");
    assert_eq!(h.footer_text, "kept text");
    let m = p.masters[0].header_footer.unwrap();
    assert_eq!((m.date, m.slide_number, m.footer), (Some(true), Some(false), Some(false)));
}

/// The notes container (instance 4) does not change the slides' settings.
#[test]
fn notes_settings_do_not_leak_into_slides() {
    let p = import(&[hf(4, HAS_SLIDE_NUMBER | HAS_FOOTER, Some("Notes footer"), None)]);
    assert!(!p.header_footer.slide_number && !p.header_footer.footer);
    assert_eq!(p.header_footer.footer_text, "");
}

/// Footer rows on slides, single slides and notes pages; the automatic date format.
#[path = "tests_notes_hf.rs"]
mod notes_hf;
