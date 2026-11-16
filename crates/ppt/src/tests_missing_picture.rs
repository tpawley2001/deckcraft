//! Picture frames whose picture is missing ([MS-ODRAW] 2.4.24 msosptPictureFrame, `pib` 2.3.23.1):
//! when `pib` names a blip that does not load (no entry, a deleted entry of size 0, or bytes that do
//! not decode), PowerPoint draws an empty picture box, a white fill with a black hairline on the
//! anchor, whatever the shape's own fill and line say.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{ColorRef, Fill, Line, Presentation, Rgba, Shape, ShapeKind};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, le32, master, slide_atom, streams_with_master};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const PICTURE_FRAME: u16 = 75;
const RECTANGLE: u16 = 1;
/// fFilled = 0 with fUsefFilled = 1.
const UNFILLED: u32 = 0x0010_0000;
/// fLine = 0 with fUsefLine = 1.
const NO_LINE: u32 = 0x0008_0000;
/// FSP flags: fHaveAnchor | fHaveSpt.
const FLAGS: u32 = 0xA00;
/// A picture index with no blip behind it (the document has no BStore).
const MISSING_PIB: u32 = 40;

/// A shape of `spt` with OPT `props`, anchored at (top 880, left 960, right 4800, bottom 3440) master units.
fn shape(spt: u16, props: &[(u16, u32)]) -> Vec<u8> {
    container(rt::SP_CONTAINER, 0, &[fsp(spt, 2049, FLAGS), fopt(props), anchor(880, 960, 4800, 3440)])
}

fn import(shapes: &[Vec<u8>]) -> Presentation {
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, shapes)]);
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, master(), slide, &[]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn one(shape: Vec<u8>) -> Shape {
    let p = import(&[shape]);
    assert_eq!(p.slides[0].shapes.len(), 1);
    p.slides[0].shapes[0].clone()
}

fn white() -> Fill {
    Fill::solid(ColorRef::rgb(Rgba::rgb(255, 255, 255)))
}

fn hairline() -> Line {
    Line::solid(ColorRef::rgb(Rgba::rgb(0, 0, 0)), 0.25)
}

fn assert_box(s: &Shape) {
    let x = s.xfrm.unwrap();
    assert!((x.x - 120.0).abs() < 1e-6 && (x.y - 110.0).abs() < 1e-6, "{x:?}");
    assert!((x.w - 480.0).abs() < 1e-6 && (x.h - 320.0).abs() < 1e-6, "{x:?}");
    assert_eq!(s.fill, Some(white()), "{:?}", s.fill);
    assert_eq!(s.line, Some(hairline()), "{:?}", s.line);
}

fn no_line(s: &Shape) -> bool {
    s.line.as_ref().is_none_or(|l| l.fill.as_ref().is_none_or(|f| *f == Fill::None))
}

#[test]
fn a_picture_frame_whose_picture_is_missing_draws_the_empty_picture_box() {
    let s = one(shape(PICTURE_FRAME, &[(prop::PIB, MISSING_PIB), (prop::FILL_BOOLS, UNFILLED), (prop::LINE_BOOLS, NO_LINE)]));
    assert_box(&s);
}

#[test]
fn a_picture_frame_without_fill_or_line_properties_draws_the_box() {
    assert_box(&one(shape(PICTURE_FRAME, &[(prop::PIB, MISSING_PIB)])));
}

/// The same rule inside a group.
#[test]
fn a_grouped_picture_frame_whose_picture_is_missing_draws_the_box() {
    let group = container(
        rt::SPGR_CONTAINER,
        0,
        &[
            container(rt::SP_CONTAINER, 0, &[atom(rt::FSPGR, 1, &le32(&[0, 0, 1000, 1000])), fsp(0, 2050, 0x201), anchor(880, 960, 4800, 3440)]),
            container(
                rt::SP_CONTAINER,
                0,
                &[
                    fsp(PICTURE_FRAME, 2051, 0x12),
                    fopt(&[(prop::PIB, MISSING_PIB), (prop::FILL_BOOLS, UNFILLED), (prop::LINE_BOOLS, NO_LINE)]),
                    atom(rt::CHILD_ANCHOR, 0, &le32(&[0, 0, 500, 500])),
                ],
            ),
        ],
    );
    let s = one(group);
    let ShapeKind::Group { children, .. } = &s.kind else { panic!("not a group: {:?}", s.kind) };
    assert_eq!(children.len(), 1);
    assert_eq!(children[0].fill, Some(white()));
    assert_eq!(children[0].line, Some(hairline()));
}

/// Guard: a picture frame with no `pib` names no picture; it is not given a box.
#[test]
fn a_picture_frame_without_a_pib_is_unchanged() {
    let s = one(shape(PICTURE_FRAME, &[(prop::FILL_BOOLS, UNFILLED), (prop::LINE_BOOLS, NO_LINE)]));
    assert!(no_line(&s), "{:?}", s.line);
    assert_eq!(s.fill, Some(Fill::None));
}

/// Guard: only picture frames get the box; a rectangle naming a missing picture keeps its own look.
#[test]
fn a_rectangle_whose_picture_is_missing_is_unchanged() {
    let s = one(shape(RECTANGLE, &[(prop::PIB, MISSING_PIB), (prop::FILL_BOOLS, UNFILLED), (prop::LINE_BOOLS, NO_LINE)]));
    assert!(no_line(&s), "{:?}", s.line);
    assert_eq!(s.fill, Some(Fill::None));
}
