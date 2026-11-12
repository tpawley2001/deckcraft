//! A shape's `Rotation` (0x0004) and its `fFlipH`/`fFlipV` bits (`OfficeArtFSP`, [MS-ODRAW] 2.2.40):
//! a binary .ppt applies the flip after the rotation, DrawingML (`a:xfrm`, ECMA-376 20.1.7.6)
//! before it. With exactly one flip the same picture is the DrawingML rotation 360 - rot; with
//! both flips or none, the rotation is unchanged.
//!
//! Measured from PowerPoint's PDF of a .ppt slide with right arrows stored as Rotation 30: with
//! flipV the arrow points up-right (DrawingML 330 + flipV), with flipH down-left (330 + flipH),
//! with both flips up-left (30 + both). A bent connector stored as Rotation 90 + flipH draws as
//! DrawingML 270 + flipH.
#![allow(clippy::unwrap_used)]

use deckcraft_model::Presentation;

use super::{MASTER_ID, anchor, fopt, fsp, slide_atom, streams_with_dgg, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};

const RIGHT_ARROW: u16 = 13;
const ROTATION: u16 = 0x0004;
/// `OfficeArtFSP` flags: fHaveAnchor | fHaveSpt, then fFlipH and fFlipV.
const BASE: u32 = 0xA00;
const FLIP_H: u32 = 0x40;
const FLIP_V: u32 = 0x80;

fn deg(d: u32) -> u32 {
    d << 16
}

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

/// A right arrow labelled `text`, stored with `rot` degrees and the flip bits `flips`.
fn arrow(spid: u32, text: &str, rot: u32, flips: u32) -> Vec<u8> {
    let kids = vec![fsp(RIGHT_ARROW, spid, BASE | flips), fopt(&[(ROTATION, deg(rot))]), anchor(1440, 624, 2400, 1000), text_box(4, text, &[])];
    container(rt::SP_CONTAINER, 0, &kids)
}

/// (rot, flipH, flipV) of the shape holding `text`.
fn turn(p: &Presentation, text: &str) -> (f64, bool, bool) {
    let s = p.slides[0].shapes.iter().find(|s| s.text.as_ref().is_some_and(|t| t.text() == text)).unwrap();
    let x = s.xfrm.as_ref().unwrap();
    (x.rot, x.flip_h, x.flip_v)
}

fn deck() -> Presentation {
    import(&[
        arrow(1025, "none", 30, 0),
        arrow(1026, "h", 30, FLIP_H),
        arrow(1027, "v", 30, FLIP_V),
        arrow(1028, "hv", 30, FLIP_H | FLIP_V),
        arrow(1029, "h90", 90, FLIP_H),
        arrow(1030, "v180", 180, FLIP_V),
        arrow(1031, "h0", 0, FLIP_H),
    ])
}

#[test]
fn one_flip_turns_the_rotation_the_other_way() {
    let p = deck();
    assert_eq!(turn(&p, "h"), (330.0, true, false));
    assert_eq!(turn(&p, "v"), (330.0, false, true));
    assert_eq!(turn(&p, "h90"), (270.0, true, false));
}

#[test]
fn no_flip_both_flips_or_no_rotation_keep_the_rotation() {
    let p = deck();
    assert_eq!(turn(&p, "none"), (30.0, false, false));
    assert_eq!(turn(&p, "hv"), (30.0, true, true));
    assert_eq!(turn(&p, "v180"), (180.0, false, true));
    assert_eq!(turn(&p, "h0"), (0.0, true, false));
}
