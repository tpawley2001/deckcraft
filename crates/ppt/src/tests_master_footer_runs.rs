//! The text formatting of a .ppt master's date, footer and slide number placeholders.
//!
//! A main master's footer-family placeholders ([MS-PPT] PlaceholderEnum 0x07 date, 0x09 footer,
//! 0x08 slide number) store a text box whose `StyleTextPropAtom` character run (TextCFException,
//! [MS-PPT] 2.9.13) gives typeface, size and colour. PowerPoint draws the slides' date, footer and
//! slide number with that formatting (measured: a master slide number run of 12 pt Arial in RGB
//! black prints as `/ArialMT 12 Tf`, fill `0 g`, on every slide).
#![allow(clippy::unwrap_used)]

use deckcraft_model::resolve::{Ctx, run};
use deckcraft_model::{PhType, Presentation, Rgba};

use super::{anchor, fsp, master_with, placeholder, slide, streams_with_master, text_box, utf16};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::text::tests::pf_bytes;

const HEADERS_FOOTERS: u16 = 0x0FD9;
const HEADERS_FOOTERS_ATOM: u16 = 0x0FDA;
const CSTRING: u16 = 0x0FBA;
/// fHasDate | fHasUserDate | fHasSlideNumber | fHasFooter.
const FLAGS: u16 = 1 | (1 << 2) | (1 << 3) | (1 << 5);

fn hf() -> Vec<u8> {
    let mut a = 0i16.to_le_bytes().to_vec();
    a.extend_from_slice(&FLAGS.to_le_bytes());
    container(HEADERS_FOOTERS, 3, &[atom(HEADERS_FOOTERS_ATOM, 0, &a), atom(CSTRING, 0, &utf16("June 2008")), atom(CSTRING, 2, &utf16("Annapolis"))])
}

/// A TextCFException with typeface (font index `face`), size and an RGB colour (`0xFE` index byte).
fn cf(face: u16, size: u16, rgb: [u8; 3]) -> Vec<u8> {
    let mut v = (0x0007_0000u32).to_le_bytes().to_vec();
    v.extend_from_slice(&face.to_le_bytes());
    v.extend_from_slice(&size.to_le_bytes());
    v.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 0xFE]);
    v
}

/// A master placeholder of `kind` whose one-character text ("*") has character run `cf`.
fn master_ph(spid: u32, kind: u8, a: (i16, i16, i16, i16), cf: &[u8]) -> Vec<u8> {
    let mut style = vec![];
    style.extend_from_slice(&2u32.to_le_bytes());
    style.extend_from_slice(&0u16.to_le_bytes());
    style.extend_from_slice(&pf_bytes(0, false));
    style.extend_from_slice(&2u32.to_le_bytes());
    style.extend_from_slice(cf);
    container(
        rt::SP_CONTAINER,
        0,
        &[fsp(1, spid, 0xA00), anchor(a.0, a.1, a.2, a.3), placeholder(kind), text_box(4, "*", &[atom(rt::STYLE_TEXT_PROP, 0, &style)])],
    )
}

fn import() -> Presentation {
    let master = master_with(&[
        master_ph(1030, 0x07, (4100, 300, 1500, 4250), &cf(1, 10, [0x00, 0x80, 0x00])),
        master_ph(1031, 0x09, (4100, 3500, 5400, 4250), &cf(0, 14, [0xC0, 0x00, 0x00])),
        master_ph(1032, 0x08, (4100, 5450, 5700, 4250), &cf(0, 12, [0x00, 0x00, 0x00])),
    ]);
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, master, slide(), &[hf()]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// (font, size, colour) of the first run of the slide's placeholder of `kind`, fully resolved.
fn slide_run(p: &Presentation, kind: PhType) -> (String, f64, Rgba) {
    let s = &p.slides[0];
    let shape = s.shapes.iter().find(|sh| sh.ph_type() == Some(kind)).unwrap_or_else(|| panic!("no {kind:?} placeholder on the slide"));
    let ctx = Ctx::for_slide(p, s).unwrap();
    let para = &shape.text.as_ref().expect("placeholder text").paragraphs[0];
    let props = para.runs.first().map(|r| r.props.clone()).unwrap_or_default();
    let r = run(&ctx, shape, para, &props);
    let font = r.font.clone().unwrap_or_default();
    let font = match font.as_str() {
        "+mn-lt" => ctx.master.theme.fonts.minor.latin.clone(),
        "+mj-lt" => ctx.master.theme.fonts.major.latin.clone(),
        _ => font,
    };
    let color = match r.fill.as_ref() {
        Some(deckcraft_model::style::Fill::Solid { color }) => ctx.color(color, None),
        other => panic!("{kind:?}: run fill is not solid: {other:?}"),
    };
    (font, r.size.unwrap_or(0.0), color)
}

#[test]
fn slide_number_takes_the_master_placeholder_run() {
    let (font, size, color) = slide_run(&import(), PhType::SlideNum);
    assert_eq!(font, "Arial");
    assert!((size - 12.0).abs() < 1e-9, "size {size}");
    assert_eq!(color, Rgba::rgb(0x00, 0x00, 0x00));
}

#[test]
fn footer_takes_the_master_placeholder_run() {
    let (font, size, color) = slide_run(&import(), PhType::Footer);
    assert_eq!(font, "Arial");
    assert!((size - 14.0).abs() < 1e-9, "size {size}");
    assert_eq!(color, Rgba::rgb(0xC0, 0x00, 0x00));
}

#[test]
fn date_takes_the_master_placeholder_run() {
    let (font, size, color) = slide_run(&import(), PhType::Date);
    assert_eq!(font, "Wingdings");
    assert!((size - 10.0).abs() < 1e-9, "size {size}");
    assert_eq!(color, Rgba::rgb(0x00, 0x80, 0x00));
}
