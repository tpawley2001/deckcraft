//! A .ppt main master that stores no title placeholder (only a body placeholder and plain shapes)
//! leaves its slides' titles top-anchored, the `anchorText` default ([MS-ODRAW] 2.3.21.2, 0x0087,
//! `msoanchorTop`), as PowerPoint draws them (govdocs 9afbaa289f slide 4: PowerPoint's title text
//! top 33.2 pt in a 90 pt box at 27.6 pt; centred it would be ~62.7 pt). The template master's
//! centred title anchor must not reach the master, its layouts or the slides.
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::Anchor;
use deckcraft_model::{PhType, Presentation, Shape};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, master_with, placeholder, slide_atom, streams_with_master, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::container;

/// A master holding only a body placeholder (placementId 0x02 MasterBody), no title placeholder.
fn body_only_master() -> Vec<u8> {
    let body = container(
        rt::SP_CONTAINER,
        0,
        &[fsp(1, 1030, 0xA00), fopt(&[(prop::TEXT_LEFT, 0)]), anchor(1300, 432, 5328, 4000), placeholder(0x02), text_box(1, "*", &[])],
    );
    master_with(&[body])
}

/// A slide whose title placeholder (0x0D) stores `title_props` (no FOPT when None).
fn slide_with_title(title_props: Option<&[(u16, u32)]>) -> Vec<u8> {
    let mut kids = vec![fsp(1, 2049, 0xA00)];
    if let Some(p) = title_props {
        kids.push(fopt(p));
    }
    kids.extend([anchor(221, 360, 5400, 941), placeholder(0x0D), text_box(0, "Principles for Change", &[])]);
    let title = container(rt::SP_CONTAINER, 0, &kids);
    container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[title])])
}

fn import(title_props: Option<&[(u16, u32)]>) -> Presentation {
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, body_only_master(), slide_with_title(title_props), &[]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn title_anchor(shapes: &[Shape]) -> Option<Option<Anchor>> {
    shapes.iter().find(|s| s.ph_type() == Some(PhType::Title)).map(|s| s.text.as_ref().and_then(|t| t.body.anchor))
}

/// The anchor the slide's title is drawn with: its own, else its layout's, else its master's,
/// else DrawingML's default (top).
fn effective_slide_title_anchor(p: &Presentation) -> Anchor {
    let slide = &p.slides[0];
    if let Some(Some(a)) = title_anchor(&slide.shapes) {
        return a;
    }
    let (master, layout) = p.master_for(slide).unwrap();
    if let Some(Some(a)) = layout.and_then(|l| title_anchor(&l.shapes)) {
        return a;
    }
    if let Some(Some(a)) = title_anchor(&master.shapes) {
        return a;
    }
    Anchor::Top
}

#[test]
fn master_title_is_top_when_the_master_stores_none() {
    let p = import(None);
    let a = title_anchor(&p.masters[0].shapes);
    assert!(matches!(a, None | Some(None) | Some(Some(Anchor::Top))), "master title anchor {a:?}");
}

#[test]
fn layout_titles_are_top_when_the_master_stores_none() {
    let p = import(None);
    for (i, l) in p.masters[0].layouts.iter().enumerate() {
        if let Some(a) = title_anchor(&l.shapes) {
            assert!(matches!(a, None | Some(Anchor::Top)), "layout {i} title anchor {a:?}");
        }
    }
}

#[test]
fn slide_title_without_anchor_is_drawn_top() {
    assert_eq!(effective_slide_title_anchor(&import(None)), Anchor::Top);
    // A FOPT without anchorText (hspMaster 0, as in the corpus decks) changes nothing.
    assert_eq!(effective_slide_title_anchor(&import(Some(&[(prop::HSP_MASTER, 0)]))), Anchor::Top);
}

#[test]
fn slide_title_with_its_own_middle_anchor_keeps_it() {
    assert_eq!(effective_slide_title_anchor(&import(Some(&[(prop::ANCHOR_TEXT, 1)]))), Anchor::Middle);
}
