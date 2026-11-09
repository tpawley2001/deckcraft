//! WordArt: OfficeArt text shapes (types 24–31, 136–175) keep their geometry text ([MS-ODRAW]
//! `gtextUNICODE` 0x00C0, `gtextSize` 0x00C3, `gtextFont` 0x00C5, Geometry Text Boolean Properties
//! 0x00FF) as a text body with the matching preset warp.
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::Align;
use deckcraft_model::{ColorRef, Fill, Presentation, Rgba, ShapeKind};

use super::super::{MASTER_ID, anchor, drawing, fsp, slide_atom, streams_with_slide, text_box, utf16};
use super::{COMPLEX, fopt_complex};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::container;

const GTEXT_UNICODE: u16 = 0x00C0;
const GTEXT_SIZE: u16 = 0x00C3;
const GTEXT_FONT: u16 = 0x00C5;
const GTEXT_BOOLS: u16 = 0x00FF;
/// fUsefGtext | fGtext.
const HAS_GTEXT: u32 = (1 << 30) | (1 << 14);
const BOLD: u32 = (1 << 21) | (1 << 5);
const ITALIC: u32 = (1 << 20) | (1 << 4);

fn z16(s: &str) -> Vec<u8> {
    let mut b = utf16(s);
    b.extend_from_slice(&[0, 0]);
    b
}

/// A WordArt shape of `shape_type` with red fill (COLORREF 0x000000FF), `text` in `font` at `size_pt`.
fn word_art(shape_type: u16, text: &str, font: Option<&str>, size_pt: Option<u32>, bools: u32, extra: Vec<Vec<u8>>) -> Vec<u8> {
    let t = z16(text);
    let mut entries = vec![(GTEXT_UNICODE | COMPLEX, t.len() as u32)];
    let mut complex = t;
    if let Some(s) = size_pt {
        entries.push((GTEXT_SIZE, s << 16));
    }
    if let Some(f) = font {
        let f = z16(f);
        entries.push((GTEXT_FONT | COMPLEX, f.len() as u32));
        complex.extend_from_slice(&f);
    }
    entries.push((GTEXT_BOOLS, bools));
    entries.push((prop::FILL_COLOR, 0x0000_00FF));
    entries.push((prop::FILL_BOOLS, 0x0010_0010));
    let mut kids = vec![fsp(shape_type, 2050, 0xA00), fopt_complex(&entries, &complex), anchor(800, 800, 4000, 2400)];
    kids.extend(extra);
    container(rt::SP_CONTAINER, 0, &kids)
}

fn import(shape: Vec<u8>) -> Presentation {
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn only_shape(p: &Presentation) -> &deckcraft_model::Shape {
    let shapes = &p.slides[0].shapes;
    assert_eq!(shapes.len(), 1);
    assert!(matches!(shapes[0].kind, ShapeKind::Shape), "{:?}", shapes[0].kind);
    &shapes[0]
}

#[test]
fn arch_up_word_art_keeps_text_font_size_and_warp() {
    let p = import(word_art(144, "Ahoy", Some("Impact"), Some(40), HAS_GTEXT | BOLD, vec![]));
    let s = only_shape(&p);
    let body = s.text.as_ref().expect("WordArt text is imported");
    assert_eq!(body.text(), "Ahoy");
    assert_eq!(body.body.warp.as_deref(), Some("textArchUp"));
    assert_eq!(body.body.from_word_art, Some(true));
    let run = &body.paragraphs[0].runs[0].props;
    assert_eq!(run.font.as_deref(), Some("Impact"));
    assert_eq!(run.size, Some(40.0));
    assert_eq!(run.bold, Some(true));
    assert_ne!(run.italic, Some(true));
    // The letters carry the fill; the box itself is not filled.
    assert_eq!(run.fill, Some(Fill::solid(ColorRef::rgb(Rgba::rgb(0xFF, 0, 0)))));
    assert_eq!(s.fill, Some(Fill::None));
}

#[test]
fn preset_warps_by_shape_type() {
    for (ty, want) in
        [(136u16, "textPlain"), (145, "textArchDown"), (156, "textWave1"), (158, "textDoubleWave1"), (175, "textCanDown"), (24, "textPlain")]
    {
        let p = import(word_art(ty, "W", None, None, HAS_GTEXT, vec![]));
        let body = only_shape(&p).text.as_ref().expect("text");
        assert_eq!(body.body.warp.as_deref(), Some(want), "shape type {ty}");
    }
}

#[test]
fn default_size_lines_and_italic() {
    let p = import(word_art(136, "Two\rLines", Some("Arial Black"), None, HAS_GTEXT | ITALIC, vec![]));
    let body = only_shape(&p).text.as_ref().expect("text");
    assert_eq!(body.paragraphs.len(), 2);
    assert_eq!(body.text(), "Two\nLines");
    let run = &body.paragraphs[1].runs[0].props;
    assert_eq!(run.size, Some(36.0), "gtextSize default 0x00240000");
    assert_eq!(run.italic, Some(true));
    assert_ne!(run.bold, Some(true));
}

#[test]
fn geometry_text_wins_over_a_client_textbox() {
    let p = import(word_art(144, "Real", None, None, HAS_GTEXT, vec![text_box(4, "Stale", &[])]));
    assert_eq!(only_shape(&p).text.as_ref().expect("text").text(), "Real");
}

/// Guard: an ordinary rectangle with a text box is unchanged (no warp, its own fill).
#[test]
fn plain_shapes_are_untouched() {
    let rect = container(
        rt::SP_CONTAINER,
        0,
        &[
            fsp(1, 2050, 0xA00),
            fopt_complex(&[(prop::FILL_COLOR, 0x0000_00FF), (prop::FILL_BOOLS, 0x0010_0010)], &[]),
            anchor(800, 800, 4000, 2400),
            text_box(4, "Box", &[]),
        ],
    );
    let p = import(rect);
    let s = only_shape(&p);
    assert_eq!(s.text.as_ref().unwrap().text(), "Box");
    assert_eq!(s.text.as_ref().unwrap().body.warp, None);
    assert_ne!(s.fill, Some(Fill::None));
}

/// `gtextAlign` ([MS-ODRAW] 2.3.22, 0x00C2): absent means centre, so every WordArt line is centred
/// in its box as PowerPoint draws it.
const GTEXT_ALIGN: u16 = 0x00C2;

#[test]
fn word_art_lines_are_centred_by_default() {
    let p = import(word_art(136, "US\rParticle\rAccelerator\rSchool", Some("Arial Black"), Some(14), HAS_GTEXT | ITALIC, vec![]));
    let body = only_shape(&p).text.as_ref().expect("text");
    assert_eq!(body.paragraphs.len(), 4);
    for (i, para) in body.paragraphs.iter().enumerate() {
        assert_eq!(para.props.align, Some(Align::Center), "line {i}");
    }
}

#[test]
fn gtext_align_maps_to_paragraph_alignment() {
    for (value, want) in [(1u32, Align::Center), (2, Align::Left), (3, Align::Right)] {
        let p = import(two_lines_with(GTEXT_ALIGN, value));
        let body = only_shape(&p).text.as_ref().expect("text");
        for para in &body.paragraphs {
            assert_eq!(para.props.align, Some(want), "gtextAlign {value}");
        }
    }
}

/// A plain-text WordArt saying "A" and "B" on two lines, with one more simple property.
fn two_lines_with(id: u16, value: u32) -> Vec<u8> {
    let t = z16("A\rB");
    let entries = vec![(GTEXT_UNICODE | COMPLEX, t.len() as u32), (GTEXT_BOOLS, HAS_GTEXT), (id, value)];
    let kids = vec![fsp(136, 2050, 0xA00), fopt_complex(&entries, &t), anchor(800, 800, 4000, 2400)];
    container(rt::SP_CONTAINER, 0, &kids)
}
