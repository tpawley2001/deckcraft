//! .ppt 3-D extrusion: the 3D Object property set ([MS-ODRAW] 2.3.16; 0x0284/0x0285 extrusion
//! forward/backward in EMU, 0x0287 extrusion colour, 0x02BF ThreeDObjectBooleanProperties) on a
//! stored shape imports as DrawingML `a:scene3d` + `a:sp3d` in `Effects::raw3d`. Default 3-D (only
//! fUsef3D + f3D stored) is a parallel oblique view up and to the right: PowerPoint's PDF of legacy
//! decks draws the back face there, i.e. camera `legacyObliqueTopRight`, depth 457200 EMU (36 pt).
#![allow(clippy::unwrap_used)]

use deckcraft_model::Presentation;

use super::{MASTER_ID, anchor, fopt, fsp, slide_atom, streams_with_dgg, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};

const RECTANGLE: u16 = 1;
/// TextHeaderAtom text type "other".
const OTHER: u32 = 4;
const THREE_D_BOOLS: u16 = 0x02BF;
const EXTRUDE_BACKWARD: u16 = 0x0285;
const EXTRUSION_COLOR: u16 = 0x0287;
/// fUsef3D + f3D.
const ON: u32 = 0x0008_0008;
/// fUsef3D, fUsefc3DMetallic, fUsefc3DUseExtrusionColor, fUsefc3DLightFace + fc3DLightFace (f3D off):
/// stored on most shapes of real legacy decks without any 3-D.
const OFF_WITH_LIGHT_FACE: u32 = 0x000F_0001;
/// f3D + fc3DUseExtrusionColor (bit 1) with both fUse bits.
const ON_WITH_COLOR: u32 = 0x000A_000A;

fn import(own: &[(u16, u32)]) -> Presentation {
    let patriarch = container(rt::SP_CONTAINER, 0, &[atom(rt::FSPGR, 1, &[0; 16]), fsp(0, 1024, 0x5)]);
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(RECTANGLE, 1026, 0xA00), fopt(own), anchor(0, 0, 5760, 4320), text_box(OTHER, "Box", &[])]);
    let dg = vec![container(rt::SPGR_CONTAINER, 0, &[patriarch, shape])];
    let drawing = container(rt::DRAWING, 0, &[container(rt::DG_CONTAINER, 0, &dg)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing]);
    let (cu, doc, pics) = streams_with_dgg(0xE391_C05F, slide, &[], &[], &[fopt(&[])]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn raw3d(p: &Presentation) -> Option<String> {
    let s = p.slides[0].shapes.iter().find(|s| s.text.as_ref().is_some_and(|t| t.text() == "Box")).expect("the rectangle imports");
    s.effects.as_ref().and_then(|e| e.raw3d.clone())
}

#[test]
fn three_d_default_extrusion_is_a_36pt_legacy_oblique_top_right() {
    let r = raw3d(&import(&[(THREE_D_BOOLS, ON)])).expect("a shape with f3D on imports its 3-D");
    assert!(r.contains("<a:scene3d>") && r.contains(r#"prst="legacyObliqueTopRight""#), "camera: {r}");
    assert!(r.contains(r#"extrusionH="457200""#), "default depth 36 pt: {r}");
    assert!(!r.contains("extrusionClr"), "no extrusion colour unless fc3DUseExtrusionColor: {r}");
}

#[test]
fn three_d_stored_backward_extrusion_sets_the_depth() {
    let r = raw3d(&import(&[(THREE_D_BOOLS, ON), (EXTRUDE_BACKWARD, 914_400)])).expect("3-D on");
    assert!(r.contains(r#"extrusionH="914400""#), "{r}");
}

#[test]
fn three_d_extrusion_colour_used_only_when_flagged() {
    // OfficeArtCOLORREF 0x0000FF66 is red 0x66, green 0xFF, blue 0x00.
    let r = raw3d(&import(&[(THREE_D_BOOLS, ON_WITH_COLOR), (EXTRUSION_COLOR, 0x0000_FF66)])).expect("3-D on");
    assert!(r.contains("<a:extrusionClr>") && r.to_uppercase().contains("66FF00"), "{r}");
    let r = raw3d(&import(&[(THREE_D_BOOLS, ON), (EXTRUSION_COLOR, 0x0000_FF66)])).expect("3-D on");
    assert!(!r.contains("extrusionClr"), "{r}");
}

#[test]
fn three_d_guard_flags_without_f3d_import_flat() {
    assert_eq!(raw3d(&import(&[(THREE_D_BOOLS, OFF_WITH_LIGHT_FACE), (EXTRUDE_BACKWARD, 914_400)])), None);
    assert_eq!(raw3d(&import(&[])), None);
}
