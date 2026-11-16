//! Embedded objects without a preview picture ([MS-ODRAW] 2.2.40 `fOleShape`, [MS-PPT] 2.7.7
//! ExObjRefAtom, MS-OLEDS 2.3.4 OLEPresentationStream): when the shape stores no `pib` (or one
//! that does not load), PowerPoint draws the empty object frame, a black hairline on the anchor
//! around a solid white box, whatever the shape's own fill and line say (measured in PowerPoint's
//! PDFs: the frame hides what lies under it even when the shape's fill is off).
#![allow(clippy::unwrap_used)]

use deckcraft_model::{ColorRef, Fill, Line, Presentation, Rgba, Shape, ShapeKind};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, le32, master, master_with, slide_atom, streams_with_master, utf16};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

const EX_OBJ_LIST_ATOM: u16 = 0x040A;
const EX_OLE_EMBED: u16 = 0x0FCC;
const EX_OLE_EMBED_ATOM: u16 = 0x0FCD;
const EX_OLE_OBJ_ATOM: u16 = 0x0FC3;
const EX_OBJ_REF_ATOM: u16 = 0x0BC1;
const EX_MEDIA_ATOM: u16 = 0x1004;
const EX_WAV_AUDIO_LINK: u16 = 0x100E;

/// The embedded object's `exObjId`.
const OBJ_ID: u32 = 2;
/// The linked sound's `exObjId`.
const SOUND_ID: u32 = 9;

/// fFilled = 0 with fUsefFilled = 1.
const UNFILLED: u32 = 0x0010_0000;
/// fLine = 0 with fUsefLine = 1.
const NO_LINE: u32 = 0x0008_0000;
/// FSP flags: fHaveAnchor | fHaveSpt | fOleShape.
const OLE_FLAGS: u32 = 0xA10;

/// The document's object list: one embedded clip-gallery object (its storage persist id names
/// nothing, as nothing of it is drawn) and one linked sound.
fn ex_obj_list() -> Vec<u8> {
    let embed = container(
        EX_OLE_EMBED,
        0,
        &[
            atom(EX_OLE_EMBED_ATOM, 0, &[0; 8]),
            atom(EX_OLE_OBJ_ATOM, 0, &le32(&[1, 0, OBJ_ID, 1, 99, 0])),
            atom(rt::CSTRING, 2, &utf16("MS_ClipArt_Gallery")),
        ],
    );
    let mut media = SOUND_ID.to_le_bytes().to_vec();
    media.extend_from_slice(&[0; 4]);
    let sound = container(EX_WAV_AUDIO_LINK, 0, &[atom(EX_MEDIA_ATOM, 0, &media), atom(rt::CSTRING, 0, &utf16("C:\\snd\\chime.wav"))]);
    container(rt::EX_OBJ_LIST, 0, &[atom(EX_OBJ_LIST_ATOM, 0, &10u32.to_le_bytes()), embed, sound])
}

/// A rectangle with FSP `flags`, OPT `props` and, with `obj`, an ExObjRefAtom to that object,
/// anchored at (top 880, left 960, right 4800, bottom 3440) master units.
fn shape(spid: u32, flags: u32, props: &[(u16, u32)], obj: Option<u32>) -> Vec<u8> {
    let mut kids = vec![fsp(1, spid, flags), fopt(props), anchor(880, 960, 4800, 3440)];
    if let Some(id) = obj {
        kids.push(container(rt::CLIENT_DATA, 0, &[atom(EX_OBJ_REF_ATOM, 0, &id.to_le_bytes())]));
    }
    container(rt::SP_CONTAINER, 0, &kids)
}

/// The lead case's object shape: fill and line both off, a picture id but no `pib`.
fn lead_shape(spid: u32) -> Vec<u8> {
    shape(spid, OLE_FLAGS, &[(prop::FILL_BOOLS, UNFILLED), (prop::LINE_BOOLS, NO_LINE)], Some(OBJ_ID))
}

fn import_with(master_record: Vec<u8>, shapes: &[Vec<u8>]) -> Presentation {
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, shapes)]);
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, master_record, slide, &[ex_obj_list()]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// The first slide's only shape, for a slide holding `shape`.
fn one(shape: Vec<u8>) -> Shape {
    let p = import_with(master(), &[shape]);
    assert_eq!(p.slides[0].shapes.len(), 1);
    p.slides[0].shapes[0].clone()
}

fn frame() -> Line {
    Line::solid(ColorRef::rgb(Rgba::rgb(0, 0, 0)), 0.25)
}

/// The frame's solid white fill.
fn white() -> Fill {
    Fill::solid(ColorRef::rgb(Rgba::rgb(255, 255, 255)))
}

fn assert_frame(s: &Shape) {
    let x = s.xfrm.unwrap();
    assert!((x.x - 120.0).abs() < 1e-6 && (x.y - 110.0).abs() < 1e-6, "{x:?}");
    assert!((x.w - 480.0).abs() < 1e-6 && (x.h - 320.0).abs() < 1e-6, "{x:?}");
    assert_eq!(s.fill, Some(white()));
    assert_eq!(s.line, Some(frame()));
    assert!(s.text.is_none());
}

fn no_line(s: &Shape) -> bool {
    s.line.as_ref().is_none_or(|l| l.fill.as_ref().is_none_or(|f| *f == Fill::None))
}

#[test]
fn an_object_without_a_preview_draws_its_frame() {
    assert_frame(&one(lead_shape(2049)));
}

#[test]
fn an_object_without_fill_or_line_properties_draws_its_frame() {
    assert_frame(&one(shape(2049, OLE_FLAGS, &[], Some(OBJ_ID))));
}

/// A `pib` naming a blip that is not there is no preview either.
#[test]
fn an_object_whose_preview_does_not_load_draws_its_frame() {
    let s = one(shape(2049, OLE_FLAGS, &[(prop::PIB, 40), (prop::FILL_BOOLS, UNFILLED), (prop::LINE_BOOLS, NO_LINE)], Some(OBJ_ID)));
    assert_frame(&s);
}

/// Guard: an object with a preview picture keeps showing it, with the line its OPT gives.
#[test]
fn an_object_with_a_preview_is_unchanged() {
    let s = one(shape(2049, OLE_FLAGS, &[(prop::PIB, 1), (prop::LINE_BOOLS, NO_LINE)], Some(OBJ_ID)));
    assert!(matches!(s.kind, ShapeKind::Picture { .. } | ShapeKind::Opaque { .. }), "{:?}", s.kind);
    assert!(no_line(&s), "{:?}", s.line);
}

/// Guard: `fOleShape` without an ExObjRefAtom names no object; nothing is added.
#[test]
fn an_object_shape_without_a_reference_is_unchanged() {
    let s = one(shape(2049, OLE_FLAGS, &[(prop::FILL_BOOLS, UNFILLED), (prop::LINE_BOOLS, NO_LINE)], None));
    assert!(no_line(&s), "{:?}", s.line);
    assert_eq!(s.fill, Some(Fill::None));
}

/// Guard: a linked sound keeps being a media clip, without a frame.
#[test]
fn a_linked_clip_without_a_preview_is_unchanged() {
    let s = one(shape(2049, OLE_FLAGS, &[(prop::FILL_BOOLS, UNFILLED), (prop::LINE_BOOLS, NO_LINE)], Some(SOUND_ID)));
    assert!(matches!(s.kind, ShapeKind::Media(_)), "{:?}", s.kind);
    assert!(no_line(&s), "{:?}", s.line);
}

/// Guard: an ordinary rectangle with its line off still draws no line.
#[test]
fn a_plain_rectangle_keeps_its_line_off() {
    let s = one(shape(2049, 0xA00, &[(prop::LINE_BOOLS, NO_LINE)], Some(OBJ_ID)));
    assert!(no_line(&s), "{:?}", s.line);
}

/// The object on the master: slides that follow the master's objects show its frame.
#[test]
fn a_master_object_without_a_preview_draws_its_frame() {
    let p = import_with(master_with(&[lead_shape(1040)]), &[]);
    assert!(p.slides[0].show_master_shapes);
    let m = &p.masters[0];
    let framed: Vec<&Shape> = m.shapes.iter().filter(|s| s.line == Some(frame())).collect();
    assert_eq!(framed.len(), 1, "{:?}", m.shapes);
    assert_frame(framed[0]);
}

/// The same rule inside a group.
#[test]
fn a_grouped_object_without_a_preview_draws_its_frame() {
    let group = container(
        rt::SPGR_CONTAINER,
        0,
        &[
            container(rt::SP_CONTAINER, 0, &[atom(rt::FSPGR, 1, &le32(&[0, 0, 1000, 1000])), fsp(0, 2050, 0x201), anchor(880, 960, 4800, 3440)]),
            container(
                rt::SP_CONTAINER,
                0,
                &[
                    fsp(1, 2051, 0x12),
                    fopt(&[(prop::FILL_BOOLS, UNFILLED), (prop::LINE_BOOLS, NO_LINE)]),
                    atom(rt::CHILD_ANCHOR, 0, &le32(&[0, 0, 500, 500])),
                    container(rt::CLIENT_DATA, 0, &[atom(EX_OBJ_REF_ATOM, 0, &OBJ_ID.to_le_bytes())]),
                ],
            ),
        ],
    );
    let s = one(group);
    let ShapeKind::Group { children, .. } = &s.kind else { panic!("not a group: {:?}", s.kind) };
    assert_eq!(children.len(), 1);
    assert_eq!(children[0].fill, Some(white()));
    assert_eq!(children[0].line, Some(frame()));
}
