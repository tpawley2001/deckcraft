//! Placeholder text stored in the slide list rather than in the shape: the shape's client text box
//! holds only an `OutlineTextRefAtom` ([MS-PPT] 2.9.78), whose index picks a text block (from its
//! `TextHeaderAtom` on) after the slide's `SlidePersistAtom` in the `SlideListWithTextContainer`
//! ([MS-PPT] 2.4.14.3). This is how PowerPoint stores title and body placeholder text.
#![allow(clippy::unwrap_used)]

use super::{MASTER_ID, anchor, drawing, fsp, placeholder, slide_atom, streams_with_outline, utf16};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::text::tests::{cf_bytes, pf_bytes};

/// A client text box holding only an outline reference.
fn outline_ref(index: u32) -> Vec<u8> {
    container(rt::CLIENT_TEXTBOX, 0, &[atom(rt::OUTLINE_TEXT_REF, 0, &index.to_le_bytes())])
}

fn shape(spid: u32, ph: u8, top: i16, text_box: Vec<u8>) -> Vec<u8> {
    container(rt::SP_CONTAINER, 0, &[fsp(1, spid, 0xA00), anchor(top, 500, 5260, top + 800), placeholder(ph), text_box])
}

/// Slide-list block 0: a title, "Outl" bold then "ine title" regular.
fn title_block() -> Vec<Vec<u8>> {
    let text = "Outline title";
    let n = text.encode_utf16().count() as u32;
    let mut style = vec![];
    style.extend_from_slice(&(n + 1).to_le_bytes());
    style.extend_from_slice(&0u16.to_le_bytes());
    style.extend_from_slice(&pf_bytes(1, false));
    for (count, bold) in [(4u32, true), (n + 1 - 4, false)] {
        style.extend_from_slice(&count.to_le_bytes());
        style.extend_from_slice(&cf_bytes(bold, 0, 40, [0, 0, 0]));
    }
    vec![
        atom(rt::TEXT_HEADER, 0, &0u32.to_le_bytes()),
        atom(rt::TEXT_CHARS, 0, &utf16(text)),
        atom(rt::STYLE_TEXT_PROP, 0, &style),
    ]
}

/// Slide-list block 1: a body, 8-bit text.
fn body_block() -> Vec<Vec<u8>> {
    vec![atom(rt::TEXT_HEADER, 0, &1u32.to_le_bytes()), atom(rt::TEXT_BYTES, 0, b"First\rSecond")]
}

fn import(shapes: &[Vec<u8>]) -> deckcraft_model::Presentation {
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, shapes)]);
    let outline = [title_block(), body_block()].concat();
    let (cu, doc, pics) = streams_with_outline(0xE391_C05F, slide, &[], &outline);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn text_of(p: &deckcraft_model::Presentation, i: usize) -> String {
    p.slides[0].shapes[i].text.as_ref().map(|t| t.text()).unwrap_or_default()
}

#[test]
fn title_placeholder_takes_its_text_from_the_slide_list() {
    let p = import(&[shape(2049, 0x0D, 400, outline_ref(0))]);
    assert_eq!(text_of(&p, 0), "Outline title");
    assert_eq!(p.slides[0].title(), "Outline title");
    let runs = &p.slides[0].shapes[0].text.as_ref().unwrap().paragraphs[0].runs;
    assert_eq!(runs.len(), 2, "{runs:?}");
    assert_eq!((runs[0].text.as_str(), runs[0].props.bold), ("Outl", Some(true)));
    assert_eq!((runs[1].text.as_str(), runs[1].props.bold), ("ine title", Some(false)));
}

#[test]
fn body_placeholder_takes_the_block_its_index_names() {
    let p = import(&[shape(2049, 0x0D, 400, outline_ref(0)), shape(2050, 0x0E, 1400, outline_ref(1))]);
    assert_eq!(text_of(&p, 0), "Outline title");
    assert_eq!(text_of(&p, 1), "First\nSecond");
    assert_eq!(p.slides[0].shapes[1].text.as_ref().unwrap().paragraphs.len(), 2);
}

#[test]
fn an_index_past_the_slide_list_keeps_the_shape_without_text() {
    let p = import(&[shape(2049, 0x0D, 400, outline_ref(7))]);
    assert_eq!(p.slides[0].shapes.len(), 1);
    assert_eq!(text_of(&p, 0), "");
}

#[test]
fn the_shapes_own_text_wins_over_its_reference() {
    let own = container(
        rt::CLIENT_TEXTBOX,
        0,
        &[atom(rt::TEXT_HEADER, 0, &0u32.to_le_bytes()), atom(rt::TEXT_CHARS, 0, &utf16("Own")), atom(rt::OUTLINE_TEXT_REF, 0, &0u32.to_le_bytes())],
    );
    let p = import(&[shape(2049, 0x0D, 400, own)]);
    assert_eq!(text_of(&p, 0), "Own");
}
