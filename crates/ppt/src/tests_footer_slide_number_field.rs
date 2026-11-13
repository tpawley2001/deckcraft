//! A .ppt main master's footer placeholder (PlaceholderEnum 0x09) can hold literal text with a
//! slide number field in it: "Module 3<TAB>Slide *", the "*" marked by a `SlideNumberMCAtom`
//! ([MS-PPT] RT_SlideNumberMetaCharAtom 0x0FD8). PowerPoint draws the footer on each slide with the
//! field showing that slide's number ("Module 3<TAB>Slide 1" on slide 1).
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::RunKind;
use deckcraft_model::{PhType, Presentation, Shape};

use super::{anchor, fsp, master_with, placeholder, slide, streams_with_master, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};

const HEADERS_FOOTERS: u16 = 0x0FD9;
const HEADERS_FOOTERS_ATOM: u16 = 0x0FDA;
/// fHasFooter, no FooterAtom: slides show the master's footer text.
const FLAGS: u16 = 1 << 5;

fn hf() -> Vec<u8> {
    let mut a = 0i16.to_le_bytes().to_vec();
    a.extend_from_slice(&FLAGS.to_le_bytes());
    container(HEADERS_FOOTERS, 3, &[atom(HEADERS_FOOTERS_ATOM, 0, &a)])
}

/// A master footer placeholder holding `text`, with a slide number field at character `at`.
fn footer_ph(text: &str, at: Option<u32>) -> Vec<u8> {
    let extra: Vec<Vec<u8>> = at.map(|at| atom(rt::SLIDE_NUMBER_MC, 0, &at.to_le_bytes())).into_iter().collect();
    container(rt::SP_CONTAINER, 0, &[fsp(1, 1031, 0xA00), anchor(4100, 3500, 5400, 4250), placeholder(0x09), text_box(4, text, &extra)])
}

/// A one-slide deck whose master's footer holds `text`; the deck's first slide number is `first`
/// (DocumentAtom firstSlideNum, offset 32 of the atom's data).
fn import(text: &str, at: Option<u32>, first: u16) -> Presentation {
    let (cu, mut doc, pics) = streams_with_master(0xE391_C05F, master_with(&[footer_ph(text, at)]), slide(), &[hf()]);
    // Document container header (8 bytes), DocumentAtom header (8 bytes), then its data.
    doc.splice(16 + 32..16 + 34, first.to_le_bytes());
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    let p = crate::import(&bytes).unwrap();
    assert_eq!(p.first_slide_number, u32::from(first));
    p
}

fn footer(p: &Presentation) -> &Shape {
    p.slides[0].shapes.iter().find(|s| s.ph_type() == Some(PhType::Footer)).expect("a footer on the slide")
}

fn text_of(s: &Shape) -> String {
    s.text
        .as_ref()
        .unwrap()
        .paragraphs
        .iter()
        .map(|para| para.runs.iter().map(|r| r.text.as_str()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

fn is_slidenum(kind: &RunKind) -> bool {
    matches!(kind, RunKind::Field { field } if field == "slidenum")
}

fn slidenum_runs(s: &Shape) -> Vec<String> {
    let runs = s.text.as_ref().unwrap().paragraphs.iter().flat_map(|p| p.runs.iter());
    runs.filter(|r| is_slidenum(&r.kind)).map(|r| r.text.clone()).collect()
}

fn last_run_is_number(s: &Shape, number: &str) {
    let last = s.text.as_ref().unwrap().paragraphs.iter().flat_map(|p| p.runs.iter()).filter(|r| !r.text.is_empty()).next_back().unwrap();
    assert!(is_slidenum(&last.kind), "last run {last:?}");
    assert_eq!(last.text, number);
}

const MODULE: &str = "Module 3\tSlide *";

#[test]
fn footer_keeps_its_slide_number_field_on_slide_one() {
    let p = import(MODULE, Some(15), 1);
    let f = footer(&p);
    assert_eq!(text_of(f), "Module 3\tSlide 1");
    last_run_is_number(f, "1");
}

#[test]
fn footer_slide_number_follows_the_slide() {
    let p = import(MODULE, Some(15), 2);
    let f = footer(&p);
    assert_eq!(text_of(f), "Module 3\tSlide 2");
    last_run_is_number(f, "2");
}

#[test]
fn footer_without_a_field_stays_plain_text() {
    let p = import("Draft only", None, 1);
    let f = footer(&p);
    assert_eq!(text_of(f), "Draft only");
    assert!(slidenum_runs(f).is_empty());
}

#[test]
fn footer_with_only_the_field_is_unchanged() {
    let p = import("*", Some(0), 1);
    let f = footer(&p);
    assert_eq!(text_of(f), "");
    assert!(slidenum_runs(f).is_empty());
}

/// Saved as .pptx and opened again, the footer still holds a live slide number field
/// (`<a:fld type="slidenum">`).
#[test]
fn footer_field_survives_a_pptx_round_trip() {
    let p = import(MODULE, Some(15), 1);
    let bytes = deckcraft_engine::cmd::file::save_bytes(&p, "pptx").unwrap();
    let back = deckcraft_engine::cmd::file::open_presentation("Footer.pptx", &bytes).unwrap();
    let f = footer(&back);
    assert_eq!(text_of(f), "Module 3\tSlide 1");
    assert_eq!(slidenum_runs(f), ["1"]);
}
