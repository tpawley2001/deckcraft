//! A .ppt main master's date/footer/slide-number text whose first TextPFException ([MS-PPT] 2.9.20)
//! stores no alignment takes the alignment of the main master's TextMasterStyleAtom ([MS-PPT] 2.9.35)
//! for its text type (textType 4, Other). PowerPoint draws such a footer left-aligned when the Other
//! style says left; a footer PF that stores its own alignment keeps it.
#![allow(clippy::unwrap_used)]

use deckcraft_model::resolve::{Ctx, para};
use deckcraft_model::text::Align;
use deckcraft_model::{PhType, Presentation};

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

fn hf() -> Vec<u8> {
    let mut a = 0i16.to_le_bytes().to_vec();
    a.extend_from_slice(&FLAGS.to_le_bytes());
    container(HEADERS_FOOTERS, 3, &[atom(HEADERS_FOOTERS_ATOM, 0, &a), atom(CSTRING, 0, &utf16("June 2008")), atom(CSTRING, 2, &utf16("Annapolis"))])
}

/// A TextPFException that stores only the bullet flags (no alignment).
fn pf_no_align() -> Vec<u8> {
    let mut v = 0x0000_0001u32.to_le_bytes().to_vec();
    v.extend_from_slice(&0u16.to_le_bytes());
    v
}

/// A master footer-family placeholder of `kind` whose text "*" has paragraph exception `pf`.
fn master_ph(spid: u32, kind: u8, a: (i16, i16, i16, i16), pf: &[u8]) -> Vec<u8> {
    let mut style = vec![];
    style.extend_from_slice(&2u32.to_le_bytes());
    style.extend_from_slice(&0u16.to_le_bytes());
    style.extend_from_slice(pf);
    style.extend_from_slice(&2u32.to_le_bytes());
    style.extend_from_slice(&0u32.to_le_bytes()); // empty TextCFException
    container(
        rt::SP_CONTAINER,
        0,
        &[fsp(1, spid, 0xA00), anchor(a.0, a.1, a.2, a.3), placeholder(kind), text_box(4, "*", &[atom(rt::STYLE_TEXT_PROP, 0, &style)])],
    )
}

/// A main master like `tests::master_with`, plus an Other (textType 4) master style with level-1
/// alignment `other_align` when given.
fn master(other_align: Option<u16>, shapes: &[Vec<u8>]) -> Vec<u8> {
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
    if let Some(a) = other_align {
        kids.push(master_style(TX_OTHER, &pf_bytes(a, false), &cf_bytes(false, 0, 14, [0, 0, 0])));
    }
    kids.push(drawing(Some(solid_background(0x0000_00FF)), shapes));
    container(rt::MAIN_MASTER, 0, &kids)
}

/// Footer and date store no alignment; the slide number stores centre (1).
fn import(other_align: Option<u16>) -> Presentation {
    let m = master(
        other_align,
        &[
            master_ph(1030, 0x07, (4100, 300, 1500, 4250), &pf_no_align()),
            master_ph(1031, 0x09, (4100, 1968, 3792, 4250), &pf_no_align()),
            master_ph(1032, 0x08, (4100, 4128, 5472, 4250), &pf_bytes(1, false)),
        ],
    );
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, m, slide(), &[hf()]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn slide_align(p: &Presentation, kind: PhType) -> Option<Align> {
    let s = &p.slides[0];
    let sh = s.shapes.iter().find(|sh| sh.ph_type() == Some(kind)).unwrap_or_else(|| panic!("no slide {kind:?} from the headers/footers atom"));
    let ctx = Ctx::for_slide(p, s).unwrap();
    let pa = &sh.text.as_ref().expect("placeholder text").paragraphs[0];
    para(&ctx, sh, pa).align
}

#[test]
fn footer_without_own_alignment_takes_the_other_style_left() {
    let p = import(Some(0));
    assert_eq!(slide_align(&p, PhType::Footer), Some(Align::Left));
}

#[test]
fn date_without_own_alignment_takes_the_other_style_left() {
    let p = import(Some(0));
    assert_eq!(slide_align(&p, PhType::Date), Some(Align::Left));
}

#[test]
fn footer_without_own_alignment_takes_the_other_style_right() {
    let p = import(Some(2));
    assert_eq!(slide_align(&p, PhType::Footer), Some(Align::Right));
}

#[test]
fn stored_footer_alignment_still_wins() {
    // Control: the slide number's own PF says centre; the Other style's left must not override it.
    let p = import(Some(0));
    assert_eq!(slide_align(&p, PhType::SlideNum), Some(Align::Center));
}

#[test]
fn no_other_style_keeps_current_behaviour() {
    // Control: without an Other master style nothing changes (stored centre stays centre).
    let p = import(None);
    assert_eq!(slide_align(&p, PhType::SlideNum), Some(Align::Center));
}
