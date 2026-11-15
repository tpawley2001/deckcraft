//! A .ppt slide's date, footer and slide number come from its master ([MS-PPT] PlaceholderEnum 0x07,
//! 0x09, 0x08 turned on by the Header & Footer settings), so they draw underneath every shape the
//! slide stores, like the rest of the master.
#![allow(clippy::unwrap_used)]

use deckcraft_model::PhType;

use super::{anchor, fsp, master_with, placeholder, slide, streams_with_master, text_box, utf16};
use crate::doc::rt;
use crate::record::build::{atom, container};

const HEADERS_FOOTERS: u16 = 0x0FD9;
const HEADERS_FOOTERS_ATOM: u16 = 0x0FDA;
const CSTRING: u16 = 0x0FBA;
/// fHasDate | fHasUserDate | fHasSlideNumber | fHasFooter.
const FLAGS: u16 = 1 | (1 << 2) | (1 << 3) | (1 << 5);

fn hf() -> Vec<u8> {
    let mut a = 0i16.to_le_bytes().to_vec();
    a.extend_from_slice(&FLAGS.to_le_bytes());
    container(HEADERS_FOOTERS, 3, &[atom(HEADERS_FOOTERS_ATOM, 0, &a), atom(CSTRING, 0, &utf16("1/18/01")), atom(CSTRING, 2, &utf16("Copyright"))])
}

fn master_ph(spid: u32, kind: u8, a: (i16, i16, i16, i16)) -> Vec<u8> {
    container(rt::SP_CONTAINER, 0, &[fsp(1, spid, 0xA00), anchor(a.0, a.1, a.2, a.3), placeholder(kind), text_box(4, "*", &[])])
}

fn import() -> deckcraft_model::Presentation {
    let master = master_with(&[
        master_ph(1030, 0x07, (4100, 300, 1500, 4250)),
        master_ph(1031, 0x09, (4100, 3500, 5400, 4250)),
        master_ph(1032, 0x08, (4100, 5450, 5700, 4250)),
    ]);
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, master, slide(), &[hf()]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn is_footer(t: Option<PhType>) -> bool {
    matches!(t, Some(PhType::Date | PhType::Footer | PhType::SlideNum))
}

#[test]
fn master_footers_come_first_in_slide_order() {
    let p = import();
    let kinds: Vec<Option<PhType>> = p.slides[0].shapes.iter().map(|s| s.ph_type()).collect();
    assert!(kinds.len() > 3, "slide shapes: {kinds:?}");
    assert_eq!(&kinds[..3], &[Some(PhType::Date), Some(PhType::Footer), Some(PhType::SlideNum)], "slide shapes: {kinds:?}");
    assert!(!kinds[3..].iter().any(|k| is_footer(*k)), "slide shapes: {kinds:?}");
}

#[test]
fn slide_shapes_keep_their_stored_order_after_the_footers() {
    let p = import();
    let own: Vec<_> = p.slides[0].shapes.iter().filter(|s| !is_footer(s.ph_type())).map(|s| s.id).collect();
    let mut sorted = own.clone();
    sorted.sort();
    assert_eq!(own, sorted, "stored shapes reordered");
    assert_eq!(p.slides[0].shapes.iter().find(|s| !is_footer(s.ph_type())).and_then(|s| s.ph_type()), Some(PhType::Title));
}
