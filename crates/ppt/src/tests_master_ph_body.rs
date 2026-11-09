//! Text-box properties a .ppt main master stores on its own placeholders ([MS-ODRAW] 2.3.21:
//! `AnchorText` 0x0087, `dxTextLeft`..`dyTextBottom` 0x0081-0x0084) win over the template master's
//! defaults. PowerPoint draws a master footer stored with `AnchorText = 2` bottom-anchored on
//! every slide.
#![allow(clippy::unwrap_used)]

use deckcraft_model::resolve::{Ctx, body};
use deckcraft_model::text::Anchor;
use deckcraft_model::{PhType, Presentation, Shape};

use super::{anchor, fopt, fsp, master_with, placeholder, slide, streams_with_master, text_box, utf16};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const HEADERS_FOOTERS: u16 = 0x0FD9;
const HEADERS_FOOTERS_ATOM: u16 = 0x0FDA;
const CSTRING: u16 = 0x0FBA;
/// fHasDate | fHasUserDate | fHasSlideNumber | fHasFooter.
const FLAGS: u16 = 1 | (1 << 2) | (1 << 3) | (1 << 5);

fn hf() -> Vec<u8> {
    let mut a = 0i16.to_le_bytes().to_vec();
    a.extend_from_slice(&FLAGS.to_le_bytes());
    container(
        HEADERS_FOOTERS,
        3,
        &[atom(HEADERS_FOOTERS_ATOM, 0, &a), atom(CSTRING, 0, &utf16("10 April 2001")), atom(CSTRING, 2, &utf16("Footer text"))],
    )
}

/// A master placeholder of `kind` at `a` (top, left, right, bottom), with `own` as its FOPT (none if empty).
fn master_ph(spid: u32, kind: u8, a: (i16, i16, i16, i16), own: &[(u16, u32)]) -> Vec<u8> {
    let mut kids = vec![fsp(1, spid, 0xA00)];
    if !own.is_empty() {
        kids.push(fopt(own));
    }
    kids.extend([anchor(a.0, a.1, a.2, a.3), placeholder(kind), text_box(4, "*", &[])]);
    container(rt::SP_CONTAINER, 0, &kids)
}

fn import() -> Presentation {
    let zero_insets = [(prop::TEXT_LEFT, 0), (prop::TEXT_TOP, 0), (prop::TEXT_RIGHT, 0), (prop::TEXT_BOTTOM, 0)];
    let footer_props: Vec<(u16, u32)> = [&[(prop::ANCHOR_TEXT, 2)][..], &zero_insets[..]].concat();
    let master = master_with(&[
        master_ph(1029, 0x01, (384, 432, 5328, 816), &[(prop::ANCHOR_TEXT, 2)]),
        master_ph(1030, 0x07, (3792, 432, 1632, 4080), &[]),
        master_ph(1031, 0x09, (3792, 1968, 3792, 4080), &footer_props),
        master_ph(1032, 0x08, (3792, 4320, 5520, 4080), &[(prop::ANCHOR_TEXT, 2)]),
    ]);
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, master, slide(), &[hf()]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn master_shape(p: &Presentation, kind: PhType) -> &Shape {
    p.masters[0].shapes.iter().find(|s| s.ph_type() == Some(kind)).unwrap_or_else(|| panic!("no {kind:?} placeholder on the master"))
}

fn master_anchor(p: &Presentation, kind: PhType) -> Option<Anchor> {
    master_shape(p, kind).text.as_ref().and_then(|t| t.body.anchor)
}

#[test]
fn master_footer_keeps_its_stored_bottom_anchor() {
    assert_eq!(master_anchor(&import(), PhType::Footer), Some(Anchor::Bottom));
}

#[test]
fn master_slide_number_keeps_its_stored_bottom_anchor() {
    assert_eq!(master_anchor(&import(), PhType::SlideNum), Some(Anchor::Bottom));
}

#[test]
fn master_title_keeps_its_stored_anchor() {
    assert_eq!(master_anchor(&import(), PhType::Title), Some(Anchor::Bottom));
}

#[test]
fn master_footer_keeps_its_stored_insets() {
    let p = import();
    let b = &master_shape(&p, PhType::Footer).text.as_ref().unwrap().body;
    assert_eq!((b.inset_l, b.inset_t, b.inset_r, b.inset_b), (Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
}

#[test]
fn slide_footer_resolves_to_the_masters_bottom_anchor() {
    let p = import();
    let s = &p.slides[0];
    let footer = s.shapes.iter().find(|sh| sh.ph_type() == Some(PhType::Footer)).expect("slide footer from the headers/footers atom");
    let ctx = Ctx::for_slide(&p, s).unwrap();
    assert_eq!(body(&ctx, footer).anchor, Some(Anchor::Bottom));
}

#[test]
fn a_master_placeholder_without_its_own_fopt_keeps_the_template_anchor() {
    // The date placeholder stores no FOPT: whatever the template master gives it today stays.
    let p = import();
    let template_date = master_shape(&p, PhType::Date).text.as_ref().and_then(|t| t.body.anchor);
    assert_ne!(template_date, Some(Anchor::Bottom), "no stored AnchorText: the template's anchor, not the footer's");
}
