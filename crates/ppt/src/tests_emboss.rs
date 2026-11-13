//! .ppt embossed text: `TextCFException.fontStyle` bit 9 ([MS-PPT] 2.9.13). PowerPoint draws an
//! embossed run in the colour beneath it (the shape's fill, else the slide background) with a thin
//! dark edge down and to the right, whatever the run's own colour.
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::Run;
use deckcraft_model::{ColorBase, ColorRef, Fill, Presentation, Rgba};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, slide_atom, streams_with_slide, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};
use crate::text::tests::pf_bytes;

/// fFilled = 1 with fUsefFilled = 1 ([MS-ODRAW] 2.3.7.43).
const FILLED: u32 = 0x0010_0010;
/// fFilled = 0 with fUsefFilled = 1.
const UNFILLED: u32 = 0x0010_0000;

/// A CF exception with the emboss mask bit (when `mask`) and fontStyle bit 9 (when `on`), size 24
/// and the RGB colour `rgb` (#RRGGBB).
fn cf(mask: bool, on: bool, rgb: u32) -> Vec<u8> {
    let m: u32 = 0x0006_0000 | if mask { 0x0200 } else { 0 };
    let mut v = m.to_le_bytes().to_vec();
    if mask {
        v.extend_from_slice(&(if on { 0x0200u16 } else { 0 }).to_le_bytes());
    }
    v.extend_from_slice(&24u16.to_le_bytes());
    v.extend_from_slice(&[(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 0xFE]);
    v
}

/// A `ColorSchemeAtom` (recInstance 1) with background `bg` and accent (index 4) `fill` (#RRGGBB).
fn scheme(bg: u32, fill: u32) -> Vec<u8> {
    let colours = [bg, 0x000000, 0x808080, 0x000099, fill, 0x0000FF, 0x00FF00, 0xFF0000];
    let bytes: Vec<u8> = colours.iter().flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8, 0]).collect();
    atom(rt::COLOR_SCHEME, 1, &bytes)
}

/// One slide with its own scheme and a text box "Raised" + " plain": the first run in CF `first`,
/// the second plain #000066. `fill` is the box's FOPT fill entries.
fn import(bg: u32, fill: &[(u16, u32)], first: Vec<u8>) -> Presentation {
    let mut style = vec![];
    style.extend_from_slice(&13u32.to_le_bytes());
    style.extend_from_slice(&0u16.to_le_bytes());
    style.extend_from_slice(&pf_bytes(0, false));
    style.extend_from_slice(&6u32.to_le_bytes());
    style.extend_from_slice(&first);
    style.extend_from_slice(&7u32.to_le_bytes());
    style.extend_from_slice(&cf(false, false, 0x000066));
    let shape = container(
        rt::SP_CONTAINER,
        0,
        &[fsp(202, 2049, 0xA00), fopt(fill), anchor(400, 500, 5260, 1200), text_box(4, "Raised plain", &[atom(rt::STYLE_TEXT_PROP, 0, &style)])],
    );
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x5), scheme(bg, 0x00CC99), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn runs(p: &Presentation) -> Vec<Run> {
    p.slides[0].shapes[0].text.as_ref().unwrap().paragraphs[0].runs.clone()
}

fn solid(r: u8, g: u8, b: u8) -> Option<Fill> {
    Some(Fill::solid(ColorRef::rgb(Rgba::rgb(r, g, b))))
}

#[test]
fn emboss_unfilled_box_draws_in_background_with_dark_edge() {
    let r = runs(&import(0xFFFFFF, &[(prop::FILL_BOOLS, UNFILLED)], cf(true, true, 0x000000)));
    assert_eq!(r[0].text, "Raised");
    assert_eq!(r[0].props.fill, solid(0xFF, 0xFF, 0xFF));
    let s = r[0].props.shadow.as_ref().expect("embossed run has an edge shadow");
    assert!(!s.inner);
    assert!((s.dir - 45.0).abs() < 1e-6, "dir {}", s.dir);
    assert!((s.dist - 1.0).abs() <= 0.05, "dist {}", s.dist);
    assert!(s.blur.abs() < 1e-9, "blur {}", s.blur);
    assert!(s.color.mods.is_empty(), "{:?}", s.color);
    let ColorBase::Rgb { rgb: c } = s.color.base else { panic!("not RGB: {:?}", s.color) };
    assert_eq!((c.r, c.g, c.b), (0, 0, 0));
    let a = f64::from(c.a) / 255.0;
    assert!((0.2..=0.35).contains(&a), "alpha {a}");
}

#[test]
fn emboss_unfilled_box_follows_scheme_background() {
    let r = runs(&import(0x336699, &[(prop::FILL_BOOLS, UNFILLED)], cf(true, true, 0x000000)));
    assert_eq!(r[0].props.fill, solid(0x33, 0x66, 0x99));
}

#[test]
fn emboss_filled_box_draws_in_fill_colour() {
    // OfficeArtCOLORREF 0x00BBGGRR: C0C0C0.
    let r = runs(&import(0xFFFFFF, &[(prop::FILL_COLOR, 0x00C0_C0C0), (prop::FILL_BOOLS, FILLED)], cf(true, true, 0x000066)));
    assert_eq!(r[0].props.fill, solid(0xC0, 0xC0, 0xC0));
    assert!(r[0].props.shadow.is_some());
}

#[test]
fn emboss_filled_box_scheme_fill_colour() {
    let r = runs(&import(0xFFFFFF, &[(prop::FILL_COLOR, 0x0800_0004), (prop::FILL_BOOLS, FILLED)], cf(true, true, 0x000066)));
    assert_eq!(r[0].props.fill, solid(0x00, 0xCC, 0x99));
}

#[test]
fn emboss_off_keeps_own_colour() {
    let r = runs(&import(0xFFFFFF, &[(prop::FILL_COLOR, 0x00C0_C0C0), (prop::FILL_BOOLS, FILLED)], cf(true, false, 0x000066)));
    assert_eq!(r[0].props.fill, solid(0x00, 0x00, 0x66));
    assert_eq!(r[0].props.shadow, None);
}

#[test]
fn emboss_is_per_run() {
    let r = runs(&import(0xFFFFFF, &[(prop::FILL_COLOR, 0x00C0_C0C0), (prop::FILL_BOOLS, FILLED)], cf(true, true, 0x000066)));
    let plain = r.last().unwrap();
    assert!(plain.text.contains("plain"), "{r:?}");
    assert_eq!(plain.props.fill, solid(0x00, 0x00, 0x66));
    assert_eq!(plain.props.shadow, None);
}
