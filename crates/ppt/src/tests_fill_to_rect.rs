//! Rectangle and shape path gradients of .ppt shapes ([MS-ODRAW] 2.3.7: fillType 5 msofillShadeCenter /
//! 6 msofillShadeShape) start from the focus rectangle the deck stores as fillToLeft 0x0193, fillToTop
//! 0x0194, fillToRight 0x0195, fillToBottom 0x0196 (16.16 fixed-point fractions of the shape, each
//! measured from the shape's left or top edge; all default 0). PowerPoint draws a fillType 5 slide
//! background with none of them stored as a gradient spreading from the top-left corner (observed in
//! PowerPoint's PDF export of a legacy deck); DeckCraft always started from the centre.
//! The model's focus is DrawingML's a:fillToRect (ECMA-376 §20.1.8.30): insets (l, t, r, b) from each edge.
#![allow(clippy::unwrap_used)]

use deckcraft_model::Presentation;
use deckcraft_model::style::{Fill, GradientShape};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, slide_atom, streams_with_slide};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::container;

const FILL_TO_LEFT: u16 = 0x0193;
const FILL_TO_TOP: u16 = 0x0194;
const FILL_TO_RIGHT: u16 = 0x0195;
const FILL_TO_BOTTOM: u16 = 0x0196;

fn import(fill_type: u32, extra: &[(u16, u32)]) -> Presentation {
    let mut props = vec![(prop::FILL_BOOLS, 0x0010_0010), (prop::FILL_TYPE, fill_type), (prop::FILL_COLOR, 0x0040_4040), (prop::FILL_BACK_COLOR, 0x00FF_FFFF)];
    props.extend_from_slice(extra);
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), fopt(&props), anchor(800, 800, 4000, 2400)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// (path, focus insets l, t, r, b rounded to 1/1000) of the only filled shape's gradient.
fn path_focus(fill_type: u32, extra: &[(u16, u32)]) -> (String, [f64; 4]) {
    let p = import(fill_type, extra);
    let shape = p.slides[0].shapes.iter().find(|s| s.fill.is_some()).expect("the rectangle imports with a fill");
    let Some(Fill::Gradient(g)) = &shape.fill else { panic!("not a gradient: {:?}", shape.fill) };
    let GradientShape::Path { path, focus } = &g.shape else { panic!("not a path gradient: {:?}", g.shape) };
    (path.clone(), focus.map(|v| (v * 1000.0).round() / 1000.0))
}

#[test]
fn rect_gradient_without_fill_to_starts_at_the_top_left_corner() {
    assert_eq!(path_focus(5, &[]), ("rect".to_string(), [0.0, 0.0, 1.0, 1.0]));
}

#[test]
fn rect_gradient_with_centred_fill_to_starts_at_the_centre() {
    let half = [(FILL_TO_LEFT, 0x8000), (FILL_TO_TOP, 0x8000), (FILL_TO_RIGHT, 0x8000), (FILL_TO_BOTTOM, 0x8000)];
    assert_eq!(path_focus(5, &half), ("rect".to_string(), [0.5, 0.5, 0.5, 0.5]));
}

#[test]
fn rect_gradient_fill_to_rect_maps_to_insets() {
    // Left 0.25, right 0.75, top 0, bottom 1 (0x10000): a band down the middle.
    let band = [(FILL_TO_LEFT, 0x4000), (FILL_TO_RIGHT, 0xC000), (FILL_TO_BOTTOM, 0x1_0000)];
    assert_eq!(path_focus(5, &band), ("rect".to_string(), [0.25, 0.0, 0.25, 0.0]));
}

#[test]
fn bottom_right_corner_focus() {
    let corner = [(FILL_TO_LEFT, 0x1_0000), (FILL_TO_TOP, 0x1_0000), (FILL_TO_RIGHT, 0x1_0000), (FILL_TO_BOTTOM, 0x1_0000)];
    assert_eq!(path_focus(5, &corner), ("rect".to_string(), [1.0, 1.0, 0.0, 0.0]));
}

#[test]
fn shape_gradient_takes_the_same_focus() {
    let half = [(FILL_TO_LEFT, 0x8000), (FILL_TO_TOP, 0x8000), (FILL_TO_RIGHT, 0x8000), (FILL_TO_BOTTOM, 0x8000)];
    assert_eq!(path_focus(6, &half), ("shape".to_string(), [0.5, 0.5, 0.5, 0.5]));
    assert_eq!(path_focus(6, &[]), ("shape".to_string(), [0.0, 0.0, 1.0, 1.0]));
}
