//! Shadows of stored .ppt shapes and the drawing defaults' `shadowStyleBooleanProperties`
//! (0x023F, [MS-ODRAW] 2.3.13.23; fShadow defaults to 0).
//!
//! The default shape properties in the `OfficeArtDggContainer` are the ones a newly drawn shape
//! gets. PowerPoint draws no shadow on a stored shape that stores no 0x023F of its own, even when
//! the drawing defaults turn the shadow on (observed in PowerPoint's PDF export of a legacy deck
//! whose defaults store 0x00030002: stars storing only a shadow colour drew no shadow).
#![allow(clippy::unwrap_used)]

use deckcraft_model::Presentation;
use deckcraft_model::style::Shadow;

use super::{MASTER_ID, anchor, fopt, fsp, slide_atom, streams_with_dgg, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const RECTANGLE: u16 = 1;
/// TextHeaderAtom text type "other".
const OTHER: u32 = 4;
/// fShadow = 1 with fUsefShadow and fUsefShadowObscured = 1.
const DEFAULT_ON: u32 = 0x0003_0002;
/// fShadow = 1 with fUsefShadow = 1.
const OWN_ON: u32 = 0x0002_0002;
/// fShadow = 0 with fUsefShadow and fUsefShadowObscured = 1.
const OWN_OFF: u32 = 0x0003_0000;
/// Shadow offset 0x6338 = 25400 EMU = 2 pt.
const OFFSET: u32 = 0x6338;

fn import(own: &[(u16, u32)], defaults: &[(u16, u32)]) -> Presentation {
    let patriarch = container(rt::SP_CONTAINER, 0, &[atom(rt::FSPGR, 1, &[0; 16]), fsp(0, 1024, 0x5)]);
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(RECTANGLE, 1026, 0xA00), fopt(own), anchor(0, 0, 5760, 4320), text_box(OTHER, "Box", &[])]);
    let dg = vec![container(rt::SPGR_CONTAINER, 0, &[patriarch, shape])];
    let drawing = container(rt::DRAWING, 0, &[container(rt::DG_CONTAINER, 0, &dg)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing]);
    let (cu, doc, pics) = streams_with_dgg(0xE391_C05F, slide, &[], &[], &[fopt(defaults)]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn shadow_of(p: &Presentation) -> Option<Shadow> {
    let s = p.slides[0].shapes.iter().find(|s| s.text.as_ref().is_some_and(|t| t.text() == "Box")).expect("the rectangle imports");
    s.effects.as_ref().and_then(|e| e.outer_shadow.clone())
}

fn defaults_on() -> Vec<(u16, u32)> {
    vec![(prop::SHADOW_BOOLS, DEFAULT_ON), (prop::SHADOW_OFFSET_X, OFFSET), (prop::SHADOW_OFFSET_Y, OFFSET)]
}

#[test]
fn default_shadow_does_not_turn_on_a_stored_shapes_shadow() {
    let p = import(&[(prop::SHADOW_COLOR, 0x0080_8080)], &defaults_on());
    assert_eq!(shadow_of(&p), None, "a shape storing no 0x023F has no shadow, whatever the drawing defaults say");
}

#[test]
fn default_shadow_own_shadow_on_keeps_the_defaults_offsets() {
    let p = import(&[(prop::SHADOW_BOOLS, OWN_ON)], &defaults_on());
    let sh = shadow_of(&p).expect("a shape that turns its shadow on has one");
    // 0x6338 EMU on both axes: 25400 EMU = 2 pt each way, so 2*sqrt(2) pt down-right.
    assert!((sh.dist - 2.0 * 2f64.sqrt()).abs() < 0.01, "dist {} from the defaults' offsets", sh.dist);
    assert!((sh.dir - 45.0).abs() < 0.5, "dir {}", sh.dir);
}

#[test]
fn default_shadow_own_shadow_off_stays_off() {
    let p = import(&[(prop::SHADOW_BOOLS, OWN_OFF)], &defaults_on());
    assert_eq!(shadow_of(&p), None);
}

#[test]
fn default_shadow_none_anywhere_is_none() {
    let p = import(&[], &[]);
    assert_eq!(shadow_of(&p), None);
}
