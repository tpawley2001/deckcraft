//! The focus rectangle of a .ppt path gradient (fillType 5 msofillShadeCenter, 6 msofillShadeShape) is
//! stored as fillToLeft 0x018D, fillToTop 0x018E, fillToRight 0x018F, fillToBottom 0x0190 ([MS-ODRAW]
//! 2.3.7); 0x0191..0x0194 are fillRectLeft/Top/Right/Bottom, which real slide backgrounds fill with the
//! slide size in EMU (fillRectRight 9150350, fillRectBottom 6864350). They must not be read as the focus.
//! Expected focus insets (DrawingML a:fillToRect, ECMA-376 §20.1.8.30) measured from PowerPoint's PDF
//! export of real decks with these exact property values: top-right corner, bottom-right corner, centre.
#![allow(clippy::unwrap_used)]

use deckcraft_model::Presentation;
use deckcraft_model::style::{Fill, GradientShape};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, slide_atom, streams_with_slide};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::container;

const TO_LEFT: u16 = 0x018D;
const TO_TOP: u16 = 0x018E;
const TO_RIGHT: u16 = 0x018F;
const TO_BOTTOM: u16 = 0x0190;
const RECT_RIGHT: u16 = 0x0193;
const RECT_BOTTOM: u16 = 0x0194;
/// What PowerPoint stores in fillRectRight/Bottom of a 720 x 540 pt slide background.
const SLIDE_RECT: [(u16, u32); 2] = [(RECT_RIGHT, 9_150_350), (RECT_BOTTOM, 6_864_350)];

fn import(fill_type: u32, extra: &[(u16, u32)]) -> Presentation {
    let mut props = vec![(prop::FILL_BOOLS, 0x0010_0010), (prop::FILL_TYPE, fill_type), (prop::FILL_COLOR, 0x0099_0000), (prop::FILL_BACK_COLOR, 0x0000_0000), (prop::FILL_FOCUS, 100)];
    props.extend_from_slice(extra);
    props.sort_by_key(|p| p.0);
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), fopt(&props), anchor(800, 800, 4000, 2400)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn focus(fill_type: u32, extra: &[(u16, u32)]) -> [f64; 4] {
    let p = import(fill_type, extra);
    let shape = p.slides[0].shapes.iter().find(|s| s.fill.is_some()).expect("the rectangle imports with a fill");
    let Some(Fill::Gradient(g)) = &shape.fill else { panic!("not a gradient: {:?}", shape.fill) };
    let GradientShape::Path { focus, .. } = &g.shape else { panic!("not a path gradient: {:?}", g.shape) };
    focus.map(|v| (v * 1000.0).round() / 1000.0)
}

#[test]
fn top_right_corner_from_fill_to_left_and_right() {
    // 734c400c98 master background: PowerPoint draws the fill colour in the top-right corner.
    let props = [(TO_LEFT, 0x1_0000), (TO_RIGHT, 0x1_0000), SLIDE_RECT[0], SLIDE_RECT[1]];
    assert_eq!(focus(5, &props), [1.0, 0.0, 0.0, 1.0]);
}

#[test]
fn bottom_right_corner_from_all_four() {
    // d0134e42d0 background: fill colour in the bottom-right corner.
    let props = [(TO_LEFT, 0x1_0000), (TO_TOP, 0x1_0000), (TO_RIGHT, 0x1_0000), (TO_BOTTOM, 0x1_0000), SLIDE_RECT[0], SLIDE_RECT[1]];
    assert_eq!(focus(5, &props), [1.0, 1.0, 0.0, 0.0]);
}

#[test]
fn shape_gradient_centre() {
    // 28bb7f4ecb / 5b52c5880f msofillShadeShape backgrounds: from the centre.
    let props = [(TO_LEFT, 0x8000), (TO_TOP, 0x8000), (TO_RIGHT, 0x8000), (TO_BOTTOM, 0x8000), SLIDE_RECT[0], SLIDE_RECT[1]];
    assert_eq!(focus(6, &props), [0.5, 0.5, 0.5, 0.5]);
}

#[test]
fn fill_rect_alone_is_not_the_focus() {
    // Only fillRect stored: the focus keeps its defaults (top-left corner).
    assert_eq!(focus(5, &SLIDE_RECT), [0.0, 0.0, 1.0, 1.0]);
}
