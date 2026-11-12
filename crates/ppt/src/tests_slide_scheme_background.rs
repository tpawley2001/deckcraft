//! A slide that keeps the master's background but uses its own colour scheme ([MS-PPT] 2.4.4
//! SlideFlags: fMasterBackground on, fMasterScheme off) shows the master background with the
//! master background's scheme colours taken from the SLIDE's scheme, as PowerPoint draws it.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{Background, ColorRef, Fill, Presentation, Rgba};

use super::{MASTER_ID, drawing, fopt, fsp, slide_atom, streams_with_master};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

/// fFilled = 1 with fUsefFilled = 1 ([MS-ODRAW] 2.3.7.43).
const FILLED: u32 = 0x0010_0010;
/// Scheme index 0 (the colour scheme's background colour), [MS-ODRAW] 2.2.2 fSchemeIndex.
const SCHEME_BG: u32 = 0x0800_0000;
/// Red as an OfficeArtCOLORREF (0x00BBGGRR).
const RED: u32 = 0x0000_00FF;

/// A `ColorSchemeAtom` (recInstance 1) whose first two colours are `bg` and `text` (#RRGGBB).
fn scheme(bg: u32, text: u32) -> Vec<u8> {
    let colours = [bg, text, 0x808080, 0x000099, 0x00CC00, 0x0000FF, 0x00FF00, 0xFF0000];
    let bytes: Vec<u8> = colours.iter().flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8, 0]).collect();
    atom(rt::COLOR_SCHEME, 1, &bytes)
}

/// A background shape with the given fill colour.
fn background(fill_color: u32) -> Vec<u8> {
    container(rt::SP_CONTAINER, 0, &[fsp(1, 1025, 0x400 | 0x800), fopt(&[(prop::FILL_COLOR, fill_color), (prop::FILL_BOOLS, FILLED)])])
}

/// A main master with a white-background scheme and a background filled with `master_fill`.
fn master(master_fill: u32) -> Vec<u8> {
    container(rt::MAIN_MASTER, 0, &[slide_atom(1, 0, 0), scheme(0xFFFFFF, 0x000000), drawing(Some(background(master_fill)), &[])])
}

/// One slide with `flags` and its own scheme whose background is #0000FF, storing no background.
fn import(master_fill: u32, flags: u16) -> Presentation {
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, flags), scheme(0x0000FF, 0x000000), drawing(None, &[])]);
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, master(master_fill), slide, &[]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// The background slide 1 shows: its own, else its layout's, else its master's.
fn effective(p: &Presentation) -> Option<Background> {
    let s = &p.slides[0];
    if let Some(b) = &s.background {
        return Some(b.clone());
    }
    for m in &p.masters {
        if let Some(l) = m.layouts.iter().find(|l| l.id == s.layout) {
            return l.background.clone().or_else(|| m.background.clone());
        }
    }
    None
}

fn solid(r: u8, g: u8, b: u8) -> Option<Background> {
    Some(Background::fill(Fill::solid(ColorRef::rgb(Rgba::rgb(r, g, b)))))
}

#[test]
fn slide_scheme_background_own_scheme_recolours_master_background() {
    // fMasterObjects | fMasterBackground, own scheme: PowerPoint paints the slide scheme's #0000FF.
    assert_eq!(effective(&import(SCHEME_BG, 0x5)), solid(0, 0, 0xFF));
}

#[test]
fn slide_scheme_background_master_scheme_keeps_master_colour() {
    // fMasterScheme on as well: the master's scheme (white background) applies.
    assert_eq!(effective(&import(SCHEME_BG, 0x7)), solid(0xFF, 0xFF, 0xFF));
}

#[test]
fn slide_scheme_background_explicit_colour_is_unchanged() {
    // A master background in a fixed RGB colour does not depend on any scheme.
    assert_eq!(effective(&import(RED, 0x5)), solid(0xFF, 0, 0));
}
