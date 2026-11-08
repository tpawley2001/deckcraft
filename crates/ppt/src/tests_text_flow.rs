//! Text boxes: `txflTextFlow` (0x0088) and the Text Boolean Properties (0x00BF: `fFitShapeToText`,
//! `fAutoTextMargin`) of [MS-ODRAW] 2.3.21 become `bodyPr` direction, autofit and insets.
#![allow(clippy::unwrap_used)]

use deckcraft_model::Presentation;
use deckcraft_model::text::{AutoFit, BodyProps, TextDir};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, slide_atom, streams_with_slide, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::container;

const TEXT_FLOW: u16 = 0x0088;
const TEXT_BOOLS: u16 = 0x00BF;
/// fUsefFitShapeToText | fFitShapeToText.
const FIT_SHAPE: u32 = (1 << 17) | (1 << 1);
/// fUsefFitShapeToText only: explicitly not fitted.
const NO_FIT_SHAPE: u32 = 1 << 17;
/// fUsefAutoTextMargin | fAutoTextMargin.
const AUTO_MARGIN: u32 = (1 << 19) | (1 << 3);

fn import(props: &[(u16, u32)]) -> Presentation {
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(202, 2050, 0xA00), fopt(props), anchor(800, 800, 4000, 2400), text_box(4, "Ahoy", &[])]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn body(props: &[(u16, u32)]) -> BodyProps {
    let p = import(props);
    let s = p.slides[0].shapes.iter().find(|s| s.text.as_ref().is_some_and(|t| t.text() == "Ahoy")).expect("the text box imports");
    s.text.as_ref().unwrap().body.clone()
}

#[test]
fn text_flow_maps_to_body_direction() {
    let horizontal = |v: Option<TextDir>| matches!(v, None | Some(TextDir::Horizontal));
    assert!(horizontal(body(&[]).vert));
    assert!(horizontal(body(&[(TEXT_FLOW, 0)]).vert));
    assert!(horizontal(body(&[(TEXT_FLOW, 4)]).vert));
    assert_eq!(body(&[(TEXT_FLOW, 1)]).vert, Some(TextDir::Vertical));
    assert_eq!(body(&[(TEXT_FLOW, 2)]).vert, Some(TextDir::Vertical270));
    assert_eq!(body(&[(TEXT_FLOW, 5)]).vert, Some(TextDir::EaVertical));
    assert!(horizontal(body(&[(TEXT_FLOW, 99)]).vert));
}

#[test]
fn fit_shape_to_text_becomes_shape_autofit() {
    assert_eq!(body(&[(TEXT_BOOLS, FIT_SHAPE)]).autofit, Some(AutoFit::Shape));
    assert_eq!(body(&[(TEXT_BOOLS, NO_FIT_SHAPE)]).autofit, Some(AutoFit::None));
    assert_eq!(body(&[]).autofit, Some(AutoFit::None));
    // Only the use bit's own value counts: fFitShapeToText without fUsefFitShapeToText is ignored.
    assert_eq!(body(&[(TEXT_BOOLS, 1 << 1)]).autofit, Some(AutoFit::None));
}

#[test]
fn automatic_margins_ignore_the_stored_insets() {
    // 25400 EMU = 2 pt.
    let insets = [(prop::TEXT_LEFT, 25400), (prop::TEXT_TOP, 25400), (prop::TEXT_RIGHT, 25400), (prop::TEXT_BOTTOM, 25400)];
    let own = body(&insets);
    assert_eq!((own.inset_l, own.inset_t, own.inset_r, own.inset_b), (Some(2.0), Some(2.0), Some(2.0), Some(2.0)));
    let mut auto = insets.to_vec();
    auto.push((TEXT_BOOLS, AUTO_MARGIN));
    let b = body(&auto);
    assert_eq!((b.inset_l, b.inset_t, b.inset_r, b.inset_b), (Some(7.2), Some(3.6), Some(7.2), Some(3.6)));
}

#[test]
fn flow_fit_and_margins_combine() {
    let b = body(&[(TEXT_FLOW, 1), (TEXT_BOOLS, FIT_SHAPE | AUTO_MARGIN)]);
    assert_eq!(b.vert, Some(TextDir::Vertical));
    assert_eq!(b.autofit, Some(AutoFit::Shape));
    assert_eq!(b.inset_l, Some(7.2));
}
