//! The Set Up Slide Show pen colour: `SlideShowDocInfoAtom.penColor` ([MS-PPT] 2.6.1), a
//! `ColorIndexStruct` (2.12.2): red, green, blue, index. Index 0..=7 is a slot of the first main
//! master's colour scheme, 0xFE the explicit bytes, anything else keeps the default.
//! The test master's scheme (tests.rs `master`): slot 3 title = 000099, slot 5 accent = 0000FF.
#![allow(clippy::unwrap_used)]

use deckcraft_color::Rgba;
use deckcraft_model::ShowSettings;

use super::file_with;
use crate::record::build::atom;

/// A `SlideShowDocInfoAtom` (80 bytes) with only the pen colour set (speaker show, no flags).
fn doc_info(pen: [u8; 4]) -> Vec<u8> {
    let mut b = pen.to_vec();
    b.resize(80, 0);
    atom(0x0401, 0, &b)
}

fn pen(p: [u8; 4]) -> Rgba {
    crate::import(&file_with(&[doc_info(p)], &[])).unwrap().show.pen_color
}

#[test]
fn an_explicit_pen_colour_is_kept() {
    assert_eq!(pen([0x12, 0x34, 0x56, 0xFE]).hex(), Rgba::rgb(0x12, 0x34, 0x56).hex());
}

#[test]
fn a_scheme_pen_colour_takes_the_master_scheme_slot() {
    // The red/green/blue bytes are ignored for a scheme index.
    assert_eq!(pen([0xAA, 0xBB, 0xCC, 3]).hex(), Rgba::rgb(0x00, 0x00, 0x99).hex());
    assert_eq!(pen([0, 0, 0, 5]).hex(), Rgba::rgb(0x00, 0x00, 0xFF).hex());
}

#[test]
fn an_undefined_index_keeps_the_default_pen() {
    let default = ShowSettings::default().pen_color;
    assert_eq!(pen([0x12, 0x34, 0x56, 0xFF]).hex(), default.hex());
    assert_eq!(pen([0x12, 0x34, 0x56, 0x08]).hex(), default.hex());
}

/// The other settings are untouched by the pen colour: the same atom with an undefined pen
/// differs only in `pen_color`.
#[test]
fn the_pen_colour_changes_nothing_else() {
    let with = crate::import(&file_with(&[doc_info([1, 2, 3, 0xFE])], &[])).unwrap().show;
    let mut without = crate::import(&file_with(&[doc_info([1, 2, 3, 0xFF])], &[])).unwrap().show;
    assert_eq!(without.pen_color.hex(), ShowSettings::default().pen_color.hex());
    without.pen_color = with.pen_color;
    assert_eq!(with, without);
}
