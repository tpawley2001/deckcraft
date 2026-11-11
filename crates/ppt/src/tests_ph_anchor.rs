//! Placeholders and the drawing defaults' `AnchorText` (0x0087, `MSOANCHOR`, [MS-ODRAW] 2.3.21.2).
//!
//! The default shape properties in the `OfficeArtDggContainer` are the ones a newly drawn shape gets.
//! Many files set `AnchorText = 1` (middle) there. A slide placeholder that stores no `AnchorText` of
//! its own keeps its master placeholder's anchor (PowerPoint draws such a body placeholder
//! top-anchored and such a title centred, as their masters say), so the converted slide shape leaves
//! the anchor unset and inherits it. Other shapes keep inheriting the default.
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::Anchor;
use deckcraft_model::{Presentation, Shape};

use super::{MASTER_ID, anchor, fopt, fsp, placeholder, slide_atom, streams_with_dgg, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const TITLE: u8 = 0x0D;
const BODY: u8 = 0x0E;

/// One slide holding `shapes`, with `defaults` (if any) as the drawing's default FOPT.
fn import(shapes: &[Vec<u8>], defaults: Option<&[(u16, u32)]>) -> Presentation {
    let patriarch = container(rt::SP_CONTAINER, 0, &[atom(rt::FSPGR, 1, &[0; 16]), fsp(0, 1024, 0x5)]);
    let mut tree = vec![patriarch];
    tree.extend_from_slice(shapes);
    let drawing = container(rt::DRAWING, 0, &[container(rt::DG_CONTAINER, 0, &[container(rt::SPGR_CONTAINER, 0, &tree)])]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing]);
    let dgg: Vec<Vec<u8>> = defaults.map(|d| vec![fopt(d)]).unwrap_or_default();
    let (cu, doc, pics) = streams_with_dgg(0xE391_C05F, slide, &[], &[], &dgg);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// A shape of `shape_type` with text of `text_type`; `ph` makes it a placeholder of that kind;
/// `own` is its own FOPT (none when empty).
fn shape(spid: u32, shape_type: u16, ph: Option<u8>, text_type: u32, text: &str, own: &[(u16, u32)]) -> Vec<u8> {
    let mut kids = vec![fsp(shape_type, spid, 0xA00)];
    if !own.is_empty() {
        kids.push(fopt(own));
    }
    kids.push(anchor(400, 500, 5260, 1200));
    kids.extend(ph.map(placeholder));
    kids.push(text_box(text_type, text, &[]));
    container(rt::SP_CONTAINER, 0, &kids)
}

fn anchor_of(p: &Presentation, text: &str) -> Option<Anchor> {
    let s: &Shape = p.slides[0]
        .shapes
        .iter()
        .find(|s| s.text.as_ref().is_some_and(|t| t.text() == text))
        .unwrap_or_else(|| panic!("no shape with text {text:?}"));
    s.text.as_ref().unwrap().body.anchor
}

const MIDDLE: &[(u16, u32)] = &[(prop::ANCHOR_TEXT, 1)];

#[test]
fn placeholders_ignore_the_drawing_defaults_anchor() {
    let p = import(&[shape(2049, 1, Some(TITLE), 0, "Title", &[]), shape(2050, 1, Some(BODY), 1, "Body text", &[])], Some(MIDDLE));
    assert_eq!(anchor_of(&p, "Title"), None, "title inherits its master's anchor");
    assert_eq!(anchor_of(&p, "Body text"), None, "body inherits its master's anchor");
}

#[test]
fn a_placeholders_own_anchor_wins() {
    let p = import(&[shape(2050, 1, Some(BODY), 1, "Body text", MIDDLE)], Some(MIDDLE));
    assert_eq!(anchor_of(&p, "Body text"), Some(Anchor::Middle));
    let p = import(&[shape(2050, 1, Some(BODY), 1, "Body text", &[(prop::ANCHOR_TEXT, 2)])], Some(&[(prop::ANCHOR_TEXT, 0)]));
    assert_eq!(anchor_of(&p, "Body text"), Some(Anchor::Bottom));
}

#[test]
fn without_drawing_defaults_placeholders_inherit_the_anchor() {
    let p = import(&[shape(2050, 1, Some(BODY), 1, "Body text", &[])], None);
    assert_eq!(anchor_of(&p, "Body text"), None);
}

/// A stored non-placeholder shape without its own `AnchorText` is top-anchored too, whatever the
/// drawing defaults say (PowerPoint draws it so; see `tests_autoshape_anchor.rs`).
#[test]
fn other_shapes_ignore_the_drawing_defaults_anchor() {
    let p = import(&[shape(2051, 1, None, 4, "Rectangle", &[])], Some(MIDDLE));
    assert_eq!(anchor_of(&p, "Rectangle"), Some(Anchor::Top));
}
