//! Turned 3-D .ppt shapes and WordArt ([MS-ODRAW] 2.3.18 "3D Object", 2.3.19 "3D Style"):
//! c3DXRotationAngle / c3DYRotationAngle (0x02C0 / 0x02C1, 16.16 degrees) become the camera's
//! `a:rot`, perspective (fc3DParallel clear in 0x02FF) a `legacyPerspectiveFront` camera,
//! parallel a `legacyObliqueFront` one, with the extrusion depth (c3DExtrudeBackward, 36 pt by
//! default) in `a:sp3d`. A shape with no turn imports as before.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{Presentation, Shape};

use super::{MASTER_ID, anchor, drawing, fsp, slide_atom, streams_with_slide, utf16};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const RECTANGLE: u16 = 1;
const TEXT_PLAIN: u16 = 136;
const COMPLEX: u16 = 0x8000;
/// f3D with its fUse bit.
const F3D: u32 = (1 << 19) | (1 << 3);
/// 18 degrees in 16.16.
const DEG18: u32 = 0x0012_0000;
/// The deck's 3D Style booleans: fc3DParallel = 0 (perspective), its fUse bit set.
const PERSPECTIVE: u32 = 0x001F_0013;
/// fc3DParallel = 1 with its fUse bit.
const PARALLEL: u32 = (1 << 18) | (1 << 2);
/// fGtext with its fUse bit.
const HAS_GTEXT: u32 = (1 << 30) | (1 << 14);

/// An FOPT with simple entries, then complex ones with their data after the table.
fn fopt(simple: &[(u16, u32)], complex: &[(u16, Vec<u8>)]) -> Vec<u8> {
    let mut b = vec![];
    for (id, op) in simple {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&op.to_le_bytes());
    }
    for (id, data) in complex {
        b.extend_from_slice(&(id | COMPLEX).to_le_bytes());
        b.extend_from_slice(&(data.len() as u32).to_le_bytes());
    }
    for (_, data) in complex {
        b.extend_from_slice(data);
    }
    atom(rt::FOPT, (simple.len() + complex.len()) as u16, &b)
}

fn import(shape_type: u16, own: &[(u16, u32)]) -> Presentation {
    let complex = if shape_type == TEXT_PLAIN {
        let mut t = utf16("The story of the bad muon data");
        t.extend_from_slice(&[0, 0]);
        vec![(prop::GTEXT_UNICODE, t)]
    } else {
        vec![]
    };
    let mut simple = own.to_vec();
    if shape_type == TEXT_PLAIN {
        simple.push((prop::GTEXT_BOOLS, HAS_GTEXT));
    }
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(shape_type, 2050, 0xA00), fopt(&simple, &complex), anchor(400, 400, 3600, 1600)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn only(p: &Presentation) -> &Shape {
    assert_eq!(p.slides[0].shapes.len(), 1);
    &p.slides[0].shapes[0]
}

fn raw3d(s: &Shape) -> Option<&str> {
    s.effects.as_ref().and_then(|e| e.raw3d.as_deref())
}

const TURNED: &[(u16, u32)] =
    &[(prop::THREE_D_OBJECT_BOOLS, F3D), (prop::C3D_X_ROTATION, DEG18), (prop::C3D_Y_ROTATION, DEG18), (prop::THREE_D_STYLE_BOOLS, PERSPECTIVE)];

#[test]
fn three_d_rotation_in_perspective_is_a_turned_legacy_perspective_camera() {
    let p = import(RECTANGLE, TURNED);
    let raw = raw3d(only(&p)).expect("the turned 3-D rectangle keeps its 3-D settings");
    assert!(raw.starts_with("<a:scene3d><a:camera prst=\"legacyPerspectiveFront\">"), "{raw}");
    // 18° = 1080000 60000ths about the horizontal axis; about the vertical axis the same 18°,
    // turned as `a:rot` turns the other way (342° = 20520000).
    assert!(raw.contains("<a:rot lat=\"1080000\" lon=\"20520000\" rev=\"0\"/>"), "{raw}");
    // The default depth: 36 pt.
    assert!(raw.contains("<a:sp3d extrusionH=\"457200\"/>"), "{raw}");
}

#[test]
fn three_d_rotation_parallel_is_a_turned_legacy_oblique_camera() {
    let mut own = TURNED.to_vec();
    own[3] = (prop::THREE_D_STYLE_BOOLS, PARALLEL);
    own.push((prop::C3D_EXTRUDE_BACKWARD, 127_000));
    let p = import(RECTANGLE, &own);
    let raw = raw3d(only(&p)).unwrap();
    assert!(raw.contains("prst=\"legacyObliqueFront\""), "{raw}");
    assert!(raw.contains("extrusionH=\"127000\""), "{raw}");
}

#[test]
fn three_d_rotation_extrusion_colour_when_used() {
    let mut own = TURNED.to_vec();
    // fc3DUseExtrusionColor and f3D, both with their fUse bits; red-green-blue 0x11, 0x22, 0x33.
    own[0] = (prop::THREE_D_OBJECT_BOOLS, F3D | (1 << 17) | (1 << 1));
    own.push((prop::C3D_EXTRUSION_COLOR, 0x0033_2211));
    let raw = raw3d(only(&import(RECTANGLE, &own))).unwrap().to_owned();
    assert!(raw.contains("<a:extrusionClr><a:srgbClr val=\"112233\"/></a:extrusionClr>"), "{raw}");
}

#[test]
fn three_d_rotation_word_art_turns_its_text() {
    let p = import(TEXT_PLAIN, TURNED);
    let s = only(&p);
    let body = s.text.as_ref().expect("WordArt is text");
    let raw = body.body.raw3d.as_deref().expect("the letters are what is drawn in 3-D");
    assert!(raw.contains("legacyPerspectiveFront") && raw.contains("lat=\"1080000\""), "{raw}");
    assert_eq!(raw3d(s), None, "the box itself is not drawn");
}

#[test]
fn three_d_rotation_none_imports_as_before() {
    // A parallel 3-D shape with no turn keeps the plain oblique camera (no `a:rot`); turn angles
    // without f3D, or nothing at all, import flat.
    let p = import(RECTANGLE, &[(prop::THREE_D_OBJECT_BOOLS, F3D), (prop::THREE_D_STYLE_BOOLS, PARALLEL)]);
    assert_eq!(
        raw3d(only(&p)),
        Some(
            r#"<a:scene3d><a:camera prst="legacyObliqueTopRight"/><a:lightRig rig="legacyFlat3" dir="t"/></a:scene3d><a:sp3d extrusionH="457200"/>"#
        )
    );
    for own in [vec![], TURNED[1..].to_vec()] {
        let p = import(RECTANGLE, &own);
        assert_eq!(only(&p).effects, None, "{own:?}");
    }
    // Unturned 3-D WordArt: the oblique 3-D goes on the letters (the text body), no `a:rot`, and
    // the box carries none (see tests_wordart_three_d.rs).
    let p = import(TEXT_PLAIN, &[(prop::THREE_D_OBJECT_BOOLS, F3D)]);
    let text3d = only(&p).text.as_ref().unwrap().body.raw3d.clone().unwrap();
    assert!(text3d.contains("legacyOblique") && !text3d.contains("<a:rot "), "{text3d}");
    assert_eq!(only(&p).effects.as_ref().and_then(|e| e.raw3d.clone()), None);
}

#[test]
fn three_d_rotation_survives_a_pptx_round_trip() {
    let p = import(RECTANGLE, TURNED);
    let before = raw3d(only(&p)).unwrap().to_owned();
    let bytes = deckcraft_engine::cmd::file::save_bytes(&p, "pptx").unwrap();
    let back = deckcraft_engine::cmd::file::open_presentation("Turned.pptx", &bytes).unwrap();
    let after = raw3d(only(&back)).expect("the pptx keeps the scene3d and sp3d");
    for part in ["legacyPerspectiveFront", "lat=\"1080000\"", "lon=\"20520000\"", "extrusionH=\"457200\""] {
        assert!(after.contains(part), "{part} lost: {before} -> {after}");
    }
    let p = import(TEXT_PLAIN, TURNED);
    let bytes = deckcraft_engine::cmd::file::save_bytes(&p, "pptx").unwrap();
    let back = deckcraft_engine::cmd::file::open_presentation("Turned.pptx", &bytes).unwrap();
    let raw = only(&back).text.as_ref().and_then(|t| t.body.raw3d.clone()).expect("WordArt keeps its 3-D text");
    assert!(raw.contains("legacyPerspectiveFront") && raw.contains("extrusionH=\"457200\""), "{raw}");
}
