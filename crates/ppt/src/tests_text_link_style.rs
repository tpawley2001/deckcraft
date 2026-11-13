//! Text ranges with a click hyperlink ([MS-PPT] 2.9.56-2.9.59 TextInteractiveInfoAtom) draw in the
//! colour scheme's hyperlink colour and underlined, whatever the character colour and underline
//! flag say: PowerPoint's PDF of old binary decks draws a white, un-underlined linked run as the
//! scheme's hyperlink colour, underlined.
#![allow(clippy::unwrap_used)]

use deckcraft_model::resolve::{self, Ctx};
use deckcraft_model::{ColorRef, Fill, Rgba, RunProps, SchemeSlot};

use super::super::{anchor, fsp, text_box};
use super::{ex_obj_list, file_with, info};
use crate::doc::rt;
use crate::record::build::{atom, container};

const TEXT: &str = "Visit site now";

/// `TextInteractiveInfoAtom` (instance 0 = click) over `[begin, end)`.
fn range(begin: i32, end: i32) -> Vec<u8> {
    let mut b = begin.to_le_bytes().to_vec();
    b.extend_from_slice(&end.to_le_bytes());
    atom(0x0FDF, 0, &b)
}

/// StyleTextPropAtom: one paragraph run and one character run over the whole text, the character
/// run setting underline OFF (fontStyle bit 2 in the mask, clear in the value) and colour white.
fn style() -> Vec<u8> {
    let n = u32::try_from(TEXT.encode_utf16().count() + 1).unwrap();
    let mut v = n.to_le_bytes().to_vec();
    v.extend_from_slice(&0u16.to_le_bytes()); // indent level
    v.extend_from_slice(&0u32.to_le_bytes()); // empty PF exception
    v.extend_from_slice(&n.to_le_bytes());
    v.extend_from_slice(&0x0004_0004u32.to_le_bytes()); // mask: underline + color
    v.extend_from_slice(&0u16.to_le_bytes()); // fontStyle: underline off
    v.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0xFE]); // ColorIndexStruct: RGB white
    v
}

/// Resolved run props of the run holding `word` and the resolved colour of a hyperlink-coloured run.
fn resolved(word: &str) -> (RunProps, Rgba, Rgba) {
    let kids = vec![
        fsp(1, 2049, 0xA00),
        anchor(100, 100, 200, 600),
        text_box(4, TEXT, &[atom(rt::STYLE_TEXT_PROP, 0, &style()), info(0, 4, 0, 0, 8, 1, None), range(6, 10)]),
    ];
    let shape = container(rt::SP_CONTAINER, 0, &kids);
    let p = crate::import(&file_with(&[ex_obj_list()], &[shape])).unwrap();
    let slide = &p.slides[0];
    let sh = &slide.shapes[0];
    let ctx = Ctx::for_slide(&p, slide).unwrap();
    let tb = sh.text.as_ref().unwrap();
    let (para, run) = tb
        .paragraphs
        .iter()
        .flat_map(|para| para.runs.iter().map(move |r| (para, r)))
        .find(|(_, r)| r.text.contains(word))
        .unwrap_or_else(|| panic!("no run with {word:?}"));
    let r = resolve::run(&ctx, sh, para, &run.props);
    let got = resolve::text_color(&ctx, &r);
    let hl = RunProps { fill: Some(Fill::solid(ColorRef::scheme(SchemeSlot::Hlink))), ..Default::default() };
    (r, got, resolve::text_color(&ctx, &hl))
}

#[test]
fn a_linked_run_takes_the_hyperlink_colour_not_its_char_colour() {
    let (_, got, hlink) = resolved("site");
    assert_eq!(got, hlink, "linked run should draw in the scheme's hyperlink colour");
}

#[test]
fn a_linked_run_is_underlined_even_with_underline_off() {
    let (r, _, _) = resolved("site");
    assert_eq!(r.underline.as_deref(), Some("sng"));
}

/// Guard: the unlinked text keeps its white colour and no underline.
#[test]
fn unlinked_text_keeps_its_char_colour_and_underline() {
    let (r, got, _) = resolved("Visit");
    assert_eq!((got.r, got.g, got.b), (255, 255, 255));
    assert_eq!(r.underline.as_deref(), Some("none"));
}
