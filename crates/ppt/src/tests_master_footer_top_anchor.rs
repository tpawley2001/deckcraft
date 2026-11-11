//! A .ppt main master's date, footer, slide-number and header placeholders that store no `AnchorText`
//! (0x0087) are top-anchored: the property's default is `msoanchorTop` ([MS-ODRAW] 2.3.21.2), and
//! PowerPoint draws such footers at the top of their box (text top = box top + 3.6 pt inset), not centred.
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

/// Date and footer store no FOPT at all; the slide number stores only insets (no `AnchorText`), the
/// title stores a bottom anchor. Geometry as in a real deck: footers at 3934..4234 master units.
fn import_unanchored() -> Presentation {
    let master = master_with(&[
        master_ph(1029, 0x01, (384, 432, 5328, 816), &[(prop::ANCHOR_TEXT, 2)]),
        master_ph(1030, 0x07, (3934, 288, 1632, 4234), &[]),
        master_ph(1031, 0x09, (3934, 1968, 3792, 4234), &[]),
        master_ph(1032, 0x08, (3934, 4128, 5472, 4234), &[(prop::TEXT_LEFT, 91440)]),
    ]);
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, master, slide(), &[hf()]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// Control: footer stores Middle (1), slide number stores Bottom (2).
fn import_anchored() -> Presentation {
    let master = master_with(&[
        master_ph(1029, 0x01, (384, 432, 5328, 816), &[]),
        master_ph(1030, 0x07, (3934, 288, 1632, 4234), &[]),
        master_ph(1031, 0x09, (3934, 1968, 3792, 4234), &[(prop::ANCHOR_TEXT, 1)]),
        master_ph(1032, 0x08, (3934, 4128, 5472, 4234), &[(prop::ANCHOR_TEXT, 2)]),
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

fn slide_anchor(p: &Presentation, kind: PhType) -> Option<Anchor> {
    let s = &p.slides[0];
    let sh = s.shapes.iter().find(|sh| sh.ph_type() == Some(kind)).unwrap_or_else(|| panic!("no slide {kind:?} from the headers/footers atom"));
    let ctx = Ctx::for_slide(p, s).unwrap();
    body(&ctx, sh).anchor
}

#[test]
fn master_footer_without_anchor_text_is_top_anchored() {
    assert_eq!(master_anchor(&import_unanchored(), PhType::Footer), Some(Anchor::Top));
}

#[test]
fn master_date_without_anchor_text_is_top_anchored() {
    assert_eq!(master_anchor(&import_unanchored(), PhType::Date), Some(Anchor::Top));
}

#[test]
fn master_slide_number_storing_only_insets_is_top_anchored() {
    assert_eq!(master_anchor(&import_unanchored(), PhType::SlideNum), Some(Anchor::Top));
}

#[test]
fn slide_footer_and_slide_number_resolve_to_top() {
    let p = import_unanchored();
    assert_eq!(slide_anchor(&p, PhType::Footer), Some(Anchor::Top));
    assert_eq!(slide_anchor(&p, PhType::SlideNum), Some(Anchor::Top));
}

#[test]
fn layout_footers_follow_the_master() {
    let p = import_unanchored();
    for l in &p.masters[0].layouts {
        for s in l.shapes.iter().filter(|s| s.ph_type() == Some(PhType::Footer)) {
            if let Some(t) = s.text.as_ref() {
                assert!(matches!(t.body.anchor, None | Some(Anchor::Top)), "layout {:?} footer anchor {:?}", l.kind, t.body.anchor);
            }
        }
    }
}

#[test]
fn stored_anchor_text_still_wins() {
    // Control.
    let p = import_anchored();
    assert_eq!(master_anchor(&p, PhType::Footer), Some(Anchor::Middle));
    assert_eq!(master_anchor(&p, PhType::SlideNum), Some(Anchor::Bottom));
    assert_eq!(slide_anchor(&p, PhType::SlideNum), Some(Anchor::Bottom));
}

#[test]
fn master_title_with_stored_anchor_is_unchanged() {
    // Control: only footer-family placeholders change.
    assert_eq!(master_anchor(&import_unanchored(), PhType::Title), Some(Anchor::Bottom));
}
