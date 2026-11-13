//! A .ppt main master's slide number placeholder (PlaceholderEnum 0x08) can hold literal text
//! around the slide number field: "VI - *", where the `SlideNumberMCAtom` ([MS-PPT] 2.9.x,
//! RT_SlideNumberMetaCharAtom 0x0FD8) marks the "*". PowerPoint draws the whole text on each
//! slide with the field replaced by the slide's number ("VI - 2" on slide 2).
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::RunKind;
use deckcraft_model::{PhType, Presentation, Shape};

use super::{anchor, fsp, master_with, placeholder, slide, streams_with_master, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};

const HEADERS_FOOTERS: u16 = 0x0FD9;
const HEADERS_FOOTERS_ATOM: u16 = 0x0FDA;
/// fHasSlideNumber.
const FLAGS: u16 = 1 << 3;

fn hf() -> Vec<u8> {
    let mut a = 0i16.to_le_bytes().to_vec();
    a.extend_from_slice(&FLAGS.to_le_bytes());
    container(HEADERS_FOOTERS, 3, &[atom(HEADERS_FOOTERS_ATOM, 0, &a)])
}

/// A master slide number placeholder holding `text`, with the field at character `at`.
fn number_ph(text: &str, at: u32) -> Vec<u8> {
    let extra = [atom(rt::SLIDE_NUMBER_MC, 0, &at.to_le_bytes())];
    container(rt::SP_CONTAINER, 0, &[fsp(1, 1032, 0xA00), anchor(4100, 5450, 5700, 4250), placeholder(0x08), text_box(4, text, &extra)])
}

/// A one-slide deck whose master's slide number placeholder holds `text`; the deck's first slide
/// number is 2 (DocumentAtom firstSlideNum, offset 32 of the atom's data).
fn import(text: &str, at: u32) -> Presentation {
    let (cu, mut doc, pics) = streams_with_master(0xE391_C05F, master_with(&[number_ph(text, at)]), slide(), &[hf()]);
    // Document container header (8 bytes), DocumentAtom header (8 bytes), then its data.
    doc.splice(16 + 32..16 + 34, 2u16.to_le_bytes());
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    let p = crate::import(&bytes).unwrap();
    assert_eq!(p.first_slide_number, 2);
    p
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

fn fields(s: &Shape) -> usize {
    let runs = s.text.as_ref().unwrap().paragraphs.iter().flat_map(|p| p.runs.iter());
    runs.filter(|r| matches!(&r.kind, RunKind::Field { field } if field == "slidenum")).count()
}

fn slide_number(p: &Presentation) -> &Shape {
    p.slides[0].shapes.iter().find(|s| s.ph_type() == Some(PhType::SlideNum)).expect("a slide number on the slide")
}

fn master_number(p: &Presentation) -> &Shape {
    p.masters[0].shapes.iter().find(|s| s.ph_type() == Some(PhType::SlideNum)).expect("a slide number on the master")
}

#[test]
fn slide_number_keeps_the_master_text_around_the_field() {
    let p = import("VI - *", 5);
    let s = slide_number(&p);
    assert_eq!(text_of(s), "VI - 2");
    assert_eq!(fields(s), 1);
    let m = master_number(&p);
    assert_eq!(text_of(m), "VI - ‹#›");
    assert_eq!(fields(m), 1);
}

#[test]
fn a_bare_field_stays_a_bare_number() {
    let p = import("*", 0);
    let s = slide_number(&p);
    assert_eq!(text_of(s), "2");
    assert_eq!(fields(s), 1);
    let m = master_number(&p);
    assert_eq!(text_of(m), "‹#›");
    // The master keeps the default bare field: one paragraph, one run.
    let body = m.text.as_ref().unwrap();
    assert_eq!(body.paragraphs.len(), 1);
    assert_eq!(body.paragraphs[0].runs.len(), 1);
}
