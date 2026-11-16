//! Turned .ppt 3-D shapes drawn in perspective ([MS-ODRAW] 3D Style properties): an explicit
//! c3DXViewpoint / c3DYViewpoint (0x02CB / 0x02CC, signed EMU, y down) picks the direction of the
//! `legacyPerspective…` camera preset; the turn stays in `a:rot`. No viewpoint: `legacyPerspectiveFront`.
#![allow(clippy::unwrap_used)]

use deckcraft_model::Presentation;

use super::{MASTER_ID, anchor, drawing, fsp, slide_atom, streams_with_slide};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const RECTANGLE: u16 = 1;
/// f3D with its fUse bit.
const F3D: u32 = (1 << 19) | (1 << 3);
/// fc3DParallel = 0 (perspective), its fUse bit set.
const PERSPECTIVE: u32 = 1 << 18;
const PLUS5: u32 = 0x0005_0000;
const MINUS5: u32 = 0xFFFB_0000;
const VP: u32 = 1_250_000;
const VP_NEG: u32 = (-1_250_000i32) as u32;
const HALF: u32 = 0x0000_8000;
const HALF_NEG: u32 = 0xFFFF_8000;
const X_VIEWPOINT: u16 = 0x02CB;
const Y_VIEWPOINT: u16 = 0x02CC;
const ORIGIN_X: u16 = 0x02CE;
const ORIGIN_Y: u16 = 0x02CF;

fn fopt(simple: &[(u16, u32)]) -> Vec<u8> {
    let mut b = vec![];
    for (id, op) in simple {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&op.to_le_bytes());
    }
    atom(rt::FOPT, simple.len() as u16, &b)
}

fn import(own: &[(u16, u32)]) -> Presentation {
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(RECTANGLE, 2050, 0xA00), fopt(own), anchor(400, 400, 3600, 1600)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn raw3d(own: &[(u16, u32)]) -> String {
    let p = import(own);
    assert_eq!(p.slides[0].shapes.len(), 1);
    p.slides[0].shapes[0].effects.as_ref().and_then(|e| e.raw3d.clone()).expect("3-D settings kept")
}

fn turned(rot: &[(u16, u32)], view: &[(u16, u32)]) -> Vec<(u16, u32)> {
    let mut v = vec![(prop::THREE_D_OBJECT_BOOLS, F3D), (prop::THREE_D_STYLE_BOOLS, PERSPECTIVE), (prop::C3D_EXTRUDE_BACKWARD, 50_800_000)];
    v.extend_from_slice(rot);
    v.extend_from_slice(view);
    v
}

#[test]
fn viewpoint_down_left_is_a_bottom_left_perspective_camera() {
    let raw = raw3d(&turned(
        &[(prop::C3D_X_ROTATION, PLUS5), (prop::C3D_Y_ROTATION, MINUS5)],
        &[(X_VIEWPOINT, VP_NEG), (Y_VIEWPOINT, VP), (ORIGIN_X, HALF_NEG), (ORIGIN_Y, HALF)],
    ));
    assert!(raw.contains("prst=\"legacyPerspectiveBottomLeft\""), "{raw}");
    assert!(raw.contains("<a:rot lat=\"300000\" lon=\"300000\" rev=\"0\"/>"), "{raw}");
}

#[test]
fn viewpoint_straight_down_is_a_bottom_perspective_camera() {
    let raw = raw3d(&turned(&[(prop::C3D_Y_ROTATION, MINUS5)], &[(X_VIEWPOINT, 0), (Y_VIEWPOINT, VP), (ORIGIN_X, 0), (ORIGIN_Y, HALF)]));
    assert!(raw.contains("prst=\"legacyPerspectiveBottom\""), "{raw}");
    assert!(raw.contains("<a:rot lat=\"0\" lon=\"300000\" rev=\"0\"/>"), "{raw}");
}

#[test]
fn viewpoint_up_right_is_a_top_right_perspective_camera() {
    let raw = raw3d(&turned(&[(prop::C3D_X_ROTATION, PLUS5)], &[(X_VIEWPOINT, VP), (Y_VIEWPOINT, VP_NEG), (ORIGIN_X, HALF), (ORIGIN_Y, HALF_NEG)]));
    assert!(raw.contains("prst=\"legacyPerspectiveTopRight\""), "{raw}");
}

#[test]
fn viewpoint_left_level_is_a_left_perspective_camera() {
    let raw = raw3d(&turned(&[(prop::C3D_X_ROTATION, PLUS5)], &[(X_VIEWPOINT, VP_NEG), (Y_VIEWPOINT, 0)]));
    assert!(raw.contains("prst=\"legacyPerspectiveLeft\""), "{raw}");
}

#[test]
fn no_viewpoint_props_stays_front() {
    let raw = raw3d(&turned(&[(prop::C3D_X_ROTATION, PLUS5)], &[]));
    assert!(raw.contains("prst=\"legacyPerspectiveFront\""), "{raw}");
}
