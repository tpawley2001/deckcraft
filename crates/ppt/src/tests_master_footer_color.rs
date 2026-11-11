//! A .ppt main master's date/footer/slide-number text whose character run (TextCFException,
//! [MS-PPT] 2.9.13) stores no colour takes the colour of the main master's TextMasterStyleAtom
//! ([MS-PPT] 2.9.35) for its text type (textType 4, Other), level 1. PowerPoint draws such footers in
//! the Other style's colour (measured on 25 of 30 real decks: Other black -> footer black, Other
//! 40458C -> footer 40458C), not in a lighter default tint of the text colour. A run that stores its
//! own colour keeps it.
#![allow(clippy::unwrap_used)]

use deckcraft_model::resolve::{Ctx, run};
use deckcraft_model::{PhType, Presentation, Rgba};

use super::{anchor, drawing, fsp, master_style, placeholder, slide, slide_atom, solid_background, streams_with_master, text_box, utf16};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::text::tests::{cf_bytes, pf_bytes};

const HEADERS_FOOTERS: u16 = 0x0FD9;
const HEADERS_FOOTERS_ATOM: u16 = 0x0FDA;
const CSTRING: u16 = 0x0FBA;
/// fHasDate | fHasUserDate | fHasSlideNumber | fHasFooter.
const FLAGS: u16 = 1 | (1 << 2) | (1 << 3) | (1 << 5);
const TX_OTHER: u16 = 4;
/// The Other style's level-1 colour in these tests.
const OTHER: [u8; 3] = [0x40, 0x45, 0x8C];

fn hf() -> Vec<u8> {
    let mut a = 0i16.to_le_bytes().to_vec();
    a.extend_from_slice(&FLAGS.to_le_bytes());
    container(HEADERS_FOOTERS, 3, &[atom(HEADERS_FOOTERS_ATOM, 0, &a), atom(CSTRING, 0, &utf16("June 2008")), atom(CSTRING, 2, &utf16("Annapolis"))])
}

/// A TextCFException storing typeface (font index 0) and size only: no colour.
fn cf_no_color(size: u16) -> Vec<u8> {
    let mut v = 0x0003_0000u32.to_le_bytes().to_vec();
    v.extend_from_slice(&0u16.to_le_bytes());
    v.extend_from_slice(&size.to_le_bytes());
    v
}

/// A TextCFException storing typeface, size and an RGB colour.
fn cf_color(size: u16, rgb: [u8; 3]) -> Vec<u8> {
    let mut v = 0x0007_0000u32.to_le_bytes().to_vec();
    v.extend_from_slice(&0u16.to_le_bytes());
    v.extend_from_slice(&size.to_le_bytes());
    v.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 0xFE]);
    v
}

/// A master footer-family placeholder of `kind` whose text "*" has character run `cf`.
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

/// A main master (scheme text colour black) with title/body styles, an Other (textType 4) style
/// of colour [`OTHER`] when `with_other`, and `shapes`.
fn master(with_other: bool, shapes: &[Vec<u8>]) -> Vec<u8> {
    let scheme: Vec<u8> = [0xFFFFFFu32, 0x000000, 0x808080, 0x000099, 0x00CC00, 0x0000FF, 0x00FF00, 0xFF0000]
        .iter()
        .flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8, 0])
        .collect();
    let mut kids = vec![
        slide_atom(1, 0, 0),
        atom(rt::COLOR_SCHEME, 1, &scheme),
        master_style(0, &pf_bytes(1, false), &cf_bytes(true, 0, 44, [0x11, 0x22, 0x33])),
        master_style(1, &pf_bytes(0, true), &cf_bytes(false, 0, 28, [0, 0, 0])),
    ];
    if with_other {
        kids.push(master_style(TX_OTHER, &pf_bytes(0, false), &cf_bytes(false, 0, 24, OTHER)));
    }
    kids.push(drawing(Some(solid_background(0x0000_00FF)), shapes));
    container(rt::MAIN_MASTER, 0, &kids)
}

/// Date and footer store no colour; the slide number stores dark red.
fn import(with_other: bool) -> Presentation {
    let m = master(
        with_other,
        &[
            master_ph(1030, 0x07, (4100, 300, 1500, 4250), &cf_no_color(10)),
            master_ph(1031, 0x09, (4100, 1968, 3792, 4250), &cf_no_color(10)),
            master_ph(1032, 0x08, (4100, 4128, 5472, 4250), &cf_color(10, [0x99, 0x00, 0x00])),
        ],
    );
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, m, slide(), &[hf()]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// (size, colour) of the first run of the slide's placeholder of `kind`, fully resolved.
fn slide_run(p: &Presentation, kind: PhType) -> (f64, Rgba) {
    let s = &p.slides[0];
    let shape = s.shapes.iter().find(|sh| sh.ph_type() == Some(kind)).unwrap_or_else(|| panic!("no slide {kind:?} from the headers/footers atom"));
    let ctx = Ctx::for_slide(p, s).unwrap();
    let para = &shape.text.as_ref().expect("placeholder text").paragraphs[0];
    let props = para.runs.first().map(|r| r.props.clone()).unwrap_or_default();
    let r = run(&ctx, shape, para, &props);
    let color = match r.fill.as_ref() {
        Some(deckcraft_model::style::Fill::Solid { color }) => ctx.color(color, None),
        other => panic!("{kind:?}: run fill is not solid: {other:?}"),
    };
    (r.size.unwrap_or(0.0), color)
}

#[test]
fn footer_without_own_colour_takes_the_other_style_colour() {
    let (size, color) = slide_run(&import(true), PhType::Footer);
    assert_eq!(color, Rgba::rgb(OTHER[0], OTHER[1], OTHER[2]));
    assert!((size - 10.0).abs() < 1e-9, "own size kept: {size}");
}

#[test]
fn date_without_own_colour_takes_the_other_style_colour() {
    let (_, color) = slide_run(&import(true), PhType::Date);
    assert_eq!(color, Rgba::rgb(OTHER[0], OTHER[1], OTHER[2]));
}

#[test]
fn stored_footer_colour_still_wins() {
    // Control: the slide number's own run says dark red; the Other style must not override it.
    let (_, color) = slide_run(&import(true), PhType::SlideNum);
    assert_eq!(color, Rgba::rgb(0x99, 0x00, 0x00));
}
