//! RecolorInfoAtom entries whose `toIndex` (entry byte 8) is below 8 recolour to that entry of the
//! containing slide's colour scheme ([MS-PPT] RecolorEntry), and META_SETBKCOLOR is recoloured too.
//! Registered from `tests_recolor_import.rs` (reuses its deck builders).
//! The synthetic slide follows the test master's scheme: background FFFFFF, text 000000, ..., title 000099.

use super::{picture, picture_bytes, wmf_pictures};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::tests::{MASTER_ID, drawing, slide_atom, streams_with_slide};
use deckcraft_model::Presentation;

/// META_HEADER, META_SETTEXTCOLOR black, META_CREATEPENINDIRECT black, META_SETBKCOLOR black, META_EOF.
fn black_wmf() -> Vec<u8> {
    let mut records = vec![];
    records.extend([5, 0, 0, 0, 0x09, 0x02, 0, 0, 0, 0]);
    records.extend([8, 0, 0, 0, 0xFA, 0x02, 0, 0, 15, 0, 0, 0, 0, 0, 0, 0]);
    records.extend([5, 0, 0, 0, 0x01, 0x02, 0, 0, 0, 0]);
    records.extend([3, 0, 0, 0, 0, 0]);
    let words = (18 + records.len()) / 2;
    let mut w = vec![1, 0, 9, 0, 0, 3];
    w.extend((words as u32).to_le_bytes());
    w.extend([1, 0, 8, 0, 0, 0, 0, 0]);
    w.extend(records);
    w
}

// Byte offsets of the COLORREFs in black_wmf(): text, pen, background.
const TEXT: usize = 24;
const PEN: usize = 40;
const BK: usize = 50;

/// One colour entry, black -> `to` / `to_index`; byte 9 holds junk, as real files do.
fn recolor_atom(to: [u8; 3], to_index: u8) -> Vec<u8> {
    let mut e = vec![1, 0];
    for c in to {
        e.extend([0, c]);
    }
    e.extend([to_index, 0x75, 0, 0]);
    e.extend([0, 0, 0, 0, 0, 0]);
    e.resize(44, 0);
    let mut b = vec![1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    b.extend(e);
    atom(rt::RECOLOR_INFO_ATOM, 0, &b)
}

fn import(recolor: Vec<u8>) -> Presentation {
    let shapes = [picture(2050, Some(recolor))];
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &shapes)]);
    let (cu, doc, _) = streams_with_slide(0xE391_C05F, slide);
    let pics = wmf_pictures(&black_wmf());
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn colour(wmf: &[u8], at: usize) -> [u8; 3] {
    [wmf[at], wmf[at + 1], wmf[at + 2]]
}

#[test]
fn to_index_0_recolours_to_the_scheme_background() {
    // toColor stays black (ignored when toIndex < 8); PowerPoint draws the scheme background colour.
    let w = picture_bytes(&import(recolor_atom([0, 0, 0], 0)), 0);
    assert_eq!(colour(&w, TEXT), [0xFF, 0xFF, 0xFF]);
    assert_eq!(colour(&w, PEN), [0xFF, 0xFF, 0xFF]);
}

#[test]
fn to_index_3_recolours_to_the_scheme_title_colour() {
    let w = picture_bytes(&import(recolor_atom([255, 51, 0], 3)), 0);
    assert_eq!(colour(&w, TEXT), [0x00, 0x00, 0x99]);
    assert_eq!(colour(&w, PEN), [0x00, 0x00, 0x99]);
}

#[test]
fn to_index_8_uses_to_color_and_recolours_set_bk_color() {
    let w = picture_bytes(&import(recolor_atom([255, 51, 0], 8)), 0);
    assert_eq!(colour(&w, TEXT), [255, 51, 0]);
    assert_eq!(colour(&w, PEN), [255, 51, 0]);
    assert_eq!(colour(&w, BK), [255, 51, 0]);
}
