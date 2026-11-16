//! RecolorInfoAtom scheme destinations (toIndex < 8) on a slide with its own colour scheme, on a slide
//! following its master's, and entries without the recolour bit. Registered from `tests_recolor_import.rs`.

use super::{black_wmf, picture, picture_bytes, wmf_pictures};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::tests::{MASTER_ID, drawing, slide_atom, streams_with_slide};
use deckcraft_model::Presentation;

// Byte offsets of the COLORREFs in black_wmf(): text, pen.
const TEXT: usize = 24;
const PEN: usize = 40;

/// One colour entry, black -> `to` / `to_index`, recolouring when `apply`.
fn recolor_atom(apply: bool, to: [u8; 3], to_index: u8) -> Vec<u8> {
    let mut e = vec![u8::from(apply), 0];
    for c in to {
        e.extend([0, c]);
    }
    e.extend([to_index, 0x50, 0, 0]);
    e.resize(44, 0);
    let mut b = vec![1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    b.extend(e);
    atom(rt::RECOLOR_INFO_ATOM, 0, &b)
}

/// A slide colour scheme: the test master's with title text 1F497D and background 102030.
fn own_scheme() -> Vec<u8> {
    let colours = [0x102030u32, 0x000000, 0x808080, 0x1F497D, 0x00CC00, 0x0000FF, 0x00FF00, 0xFF0000];
    let bytes: Vec<u8> = colours.iter().flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8, 0]).collect();
    atom(rt::COLOR_SCHEME, 1, &bytes)
}

fn import(recolor: Vec<u8>, own: bool) -> Presentation {
    let shapes = [picture(2050, Some(recolor))];
    let mut parts = vec![slide_atom(1, MASTER_ID, if own { 0x5 } else { 0x7 })];
    if own {
        parts.push(own_scheme());
    }
    parts.push(drawing(None, &shapes));
    let slide = container(rt::SLIDE, 0, &parts);
    let (cu, doc, _) = streams_with_slide(0xE391_C05F, slide);
    let pics = wmf_pictures(&black_wmf());
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn colour(wmf: &[u8], at: usize) -> [u8; 3] {
    [wmf[at], wmf[at + 1], wmf[at + 2]]
}

#[test]
fn to_index_takes_the_slides_own_scheme() {
    let w = picture_bytes(&import(recolor_atom(true, [0, 0, 0], 3), true), 0);
    assert_eq!(colour(&w, TEXT), [0x1F, 0x49, 0x7D]);
    assert_eq!(colour(&w, PEN), [0x1F, 0x49, 0x7D]);
    let w = picture_bytes(&import(recolor_atom(true, [0, 0, 0], 0), true), 0);
    assert_eq!(colour(&w, TEXT), [0x10, 0x20, 0x30]);
}

#[test]
fn to_index_on_a_slide_following_the_master_takes_the_master_scheme() {
    // The test master's accent (entry 5) is 0000FF.
    let w = picture_bytes(&import(recolor_atom(true, [0, 0, 0], 5), false), 0);
    assert_eq!(colour(&w, TEXT), [0x00, 0x00, 0xFF]);
}

#[test]
fn entry_without_the_recolour_bit_leaves_the_picture_alone() {
    let w = picture_bytes(&import(recolor_atom(false, [0, 0, 0], 0), true), 0);
    assert_eq!(w, black_wmf());
}
