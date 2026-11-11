//! A shape's `cdirFont` (0x0089, `MSOCDIR`, [MS-ODRAW] text properties): the direction of its text
//! relative to the shape, in 90-degree clockwise steps, imported as the text body's extra rotation.
//!
//! Measured in PowerPoint: pentagon arrows stored with `Rotation` 180 and `cdirFont` 2 point left and
//! their labels are drawn upright (the two rotations add up to 360).
#![allow(clippy::unwrap_used)]

use deckcraft_model::Presentation;

use super::{MASTER_ID, anchor, fopt, fsp, slide_atom, streams_with_dgg, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const HOME_PLATE: u16 = 15;
const TEXT_BOX: u16 = 202;
const CDIR_FONT: u16 = 0x0089;
/// 180 degrees as a 16.16 fixed-point `Rotation`.
const ROT_180: u32 = 180 << 16;

/// One slide holding `shapes`.
fn import(shapes: &[Vec<u8>]) -> Presentation {
    let patriarch = container(rt::SP_CONTAINER, 0, &[atom(rt::FSPGR, 1, &[0; 16]), fsp(0, 1024, 0x5)]);
    let mut tree = vec![patriarch];
    tree.extend_from_slice(shapes);
    let drawing = container(rt::DRAWING, 0, &[container(rt::DG_CONTAINER, 0, &[container(rt::SPGR_CONTAINER, 0, &tree)])]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing]);
    let (cu, doc, pics) = streams_with_dgg(0xE391_C05F, slide, &[], &[], &[]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// A shape of `shape_type` holding `text`, with its own FOPT `own`.
fn shape(spid: u32, shape_type: u16, text: &str, own: &[(u16, u32)]) -> Vec<u8> {
    let kids = vec![fsp(shape_type, spid, 0xA00), fopt(own), anchor(1440, 624, 5280, 3656), text_box(4, text, &[])];
    container(rt::SP_CONTAINER, 0, &kids)
}

fn find<'a>(p: &'a Presentation, text: &str) -> &'a deckcraft_model::Shape {
    p.slides[0].shapes.iter().find(|s| s.text.as_ref().is_some_and(|t| t.text() == text)).unwrap_or_else(|| panic!("no shape with text {text:?}"))
}

fn text_rot(p: &Presentation, text: &str) -> Option<f64> {
    find(p, text).text.as_ref().unwrap().body.rot
}

#[test]
fn a_rotated_arrow_with_cdir_180_keeps_its_rotation_and_turns_its_text_back() {
    let p = import(&[shape(2050, HOME_PLATE, "ORF1", &[(prop::ROTATION, ROT_180), (CDIR_FONT, 2)])]);
    assert_eq!(find(&p, "ORF1").xfrm.as_ref().unwrap().rot, 180.0, "the shape's own rotation is unchanged");
    assert_eq!(text_rot(&p, "ORF1"), Some(180.0));
}

#[test]
fn each_cdir_value_maps_to_its_clockwise_turn() {
    let p = import(&[
        shape(2050, HOME_PLATE, "d0", &[(CDIR_FONT, 0)]),
        shape(2051, HOME_PLATE, "d90", &[(CDIR_FONT, 1)]),
        shape(2052, TEXT_BOX, "d180", &[(CDIR_FONT, 2)]),
        shape(2053, TEXT_BOX, "d270", &[(CDIR_FONT, 3)]),
        shape(2054, HOME_PLATE, "bad", &[(CDIR_FONT, 7)]),
    ]);
    assert_eq!(text_rot(&p, "d0"), None);
    assert_eq!(text_rot(&p, "d90"), Some(90.0));
    assert_eq!(text_rot(&p, "d180"), Some(180.0));
    assert_eq!(text_rot(&p, "d270"), Some(270.0));
    assert_eq!(text_rot(&p, "bad"), None);
}

#[test]
fn without_cdir_font_there_is_no_extra_text_rotation() {
    let p = import(&[shape(2050, HOME_PLATE, "plain", &[(prop::ROTATION, ROT_180)])]);
    assert_eq!(text_rot(&p, "plain"), None);
}

#[test]
fn the_text_rotation_is_saved_to_pptx_as_body_pr_rot() {
    let p = import(&[shape(2050, HOME_PLATE, "ORF2", &[(prop::ROTATION, ROT_180), (CDIR_FONT, 2)])]);
    let bytes = deckcraft_engine::cmd::file::save_bytes(&p, "pptx").unwrap();
    let back = deckcraft_engine::cmd::file::open_presentation("back.pptx", &bytes).unwrap();
    assert_eq!(text_rot(&back, "ORF2"), Some(180.0));
}
