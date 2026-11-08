//! The date, footer and slide number placeholders of a .ppt master ([MS-PPT] PlaceholderEnum 0x07,
//! 0x09, 0x08) set where the slides' date, footer and slide number go, on every layout of the master.
#![allow(clippy::unwrap_used)]

use deckcraft_model::PhType;
use deckcraft_model::resolve::{Ctx, xfrm};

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
    container(HEADERS_FOOTERS, 3, &[atom(HEADERS_FOOTERS_ATOM, 0, &a), atom(CSTRING, 0, &utf16("June 16-20, 2008")), atom(CSTRING, 2, &utf16("Annapolis"))])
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
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, master, slide(), &[hf()], &[]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn slide_xfrm(p: &deckcraft_model::Presentation, kind: PhType) -> (f64, f64, f64, f64) {
    let s = &p.slides[0];
    let shape = s.shapes.iter().find(|sh| sh.ph_type() == Some(kind)).unwrap_or_else(|| panic!("no {kind:?} placeholder on the slide"));
    let ctx = Ctx::for_slide(p, s).unwrap();
    let x = xfrm(&ctx, shape);
    (x.x, x.y, x.w, x.h)
}

#[test]
fn slide_date_sits_where_the_master_puts_it() {
    assert_eq!(slide_xfrm(&import(), PhType::Date), (37.5, 512.5, 150.0, 18.75));
}

#[test]
fn slide_footer_sits_where_the_master_puts_it() {
    assert_eq!(slide_xfrm(&import(), PhType::Footer), (437.5, 512.5, 237.5, 18.75));
}

#[test]
fn slide_number_sits_where_the_master_puts_it() {
    assert_eq!(slide_xfrm(&import(), PhType::SlideNum), (681.25, 512.5, 31.25, 18.75));
}

#[test]
fn every_layout_takes_the_master_date_position() {
    let p = import();
    let m = &p.masters[0];
    let mut seen = 0;
    for l in &m.layouts {
        if let Some(d) = l.shapes.iter().find(|s| s.ph_type() == Some(PhType::Date)) {
            let ctx = Ctx::for_layout(&p, m, l);
            let x = xfrm(&ctx, d);
            assert_eq!((x.x, x.y, x.w, x.h), (37.5, 512.5, 150.0, 18.75), "layout {}", l.name);
            seen += 1;
        }
    }
    assert!(seen > 0, "no layout has a date placeholder");
}
