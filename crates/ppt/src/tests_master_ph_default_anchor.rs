//! A .ppt master placeholder that stores no `AnchorText` ([MS-ODRAW] 2.3.21.2, 0x0087; default
//! `msoanchorTop`) is top-anchored, as PowerPoint draws it: the template's centred title anchor
//! must not leak onto the master or its layouts.
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::Anchor;
use deckcraft_model::{PhType, Presentation, Shape};

use super::{anchor, fopt, fsp, master_with, placeholder, slide, streams_with_master, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::container;

fn master_ph(spid: u32, kind: u8, a: (i16, i16, i16, i16), own: Option<&[(u16, u32)]>) -> Vec<u8> {
    let mut kids = vec![fsp(1, spid, 0xA00)];
    if let Some(own) = own {
        kids.push(fopt(own));
    }
    kids.extend([anchor(a.0, a.1, a.2, a.3), placeholder(kind), text_box(4, "*", &[])]);
    container(rt::SP_CONTAINER, 0, &kids)
}

fn import(title_props: Option<&[(u16, u32)]>) -> Presentation {
    let master = master_with(&[
        master_ph(1029, 0x01, (384, 432, 5328, 1216), title_props),
        master_ph(1030, 0x02, (1300, 432, 5328, 4000), Some(&[(prop::TEXT_LEFT, 0)])),
    ]);
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, master, slide(), &[]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn title_anchor(shapes: &[Shape]) -> Option<Option<Anchor>> {
    shapes.iter().find(|s| s.ph_type() == Some(PhType::Title)).map(|s| s.text.as_ref().and_then(|t| t.body.anchor))
}

#[test]
fn master_title_with_fopt_but_no_anchor_is_top() {
    let p = import(Some(&[(prop::TEXT_LEFT, 0)]));
    assert_eq!(title_anchor(&p.masters[0].shapes), Some(Some(Anchor::Top)));
}

#[test]
fn master_title_without_fopt_is_top() {
    let p = import(None);
    assert_eq!(title_anchor(&p.masters[0].shapes), Some(Some(Anchor::Top)));
}

#[test]
fn layout_titles_are_not_centred_when_the_master_stores_no_anchor() {
    let p = import(Some(&[(prop::TEXT_LEFT, 0)]));
    for (i, l) in p.masters[0].layouts.iter().enumerate() {
        if let Some(a) = title_anchor(&l.shapes) {
            assert!(matches!(a, None | Some(Anchor::Top)), "layout {i} title anchor {a:?}");
        }
    }
}

#[test]
fn stored_bottom_anchor_still_wins() {
    let p = import(Some(&[(prop::ANCHOR_TEXT, 2)]));
    assert_eq!(title_anchor(&p.masters[0].shapes), Some(Some(Anchor::Bottom)));
}
