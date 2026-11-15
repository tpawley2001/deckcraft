//! Sigma-eased .ppt mirrored gradients blend in gamma-2.2 light ([MS-ODRAW] fillShadeType 0x019C).
//! Measured from PowerPoint's PDF export (fillType 7, fillFocus -50 slide backgrounds): with bit 3
//! (0x8) set, and when no fillShadeType is stored at all, each half follows w = 3s^2 - 2s^3 applied
//! to (v/255)^2.2 per channel, e.g. edge 71 -> centre 153 runs 71, 83, 107, 131, 147, 153 at
//! s = 0, .2, .4, .6, .8, 1, and 0 -> 255 rises steeply (about 48 at s = .1).
#![allow(clippy::unwrap_used)]

use deckcraft_model::style::Fill;

use super::{MASTER_ID, anchor, drawing, fopt, fsp, slide_atom, streams_with_slide};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::container;

/// Blue channel of each gradient stop of a fillType 7 shape (fill and back colours are pure blue
/// levels), with the stop positions.
fn blues(fill_blue: u8, back_blue: u8, focus: i32, shade: Option<u32>) -> Vec<(f64, u8)> {
    let bgr = |b: u8| u32::from(b) << 16;
    let mut props =
        vec![(prop::FILL_BOOLS, 0x0010_0010), (prop::FILL_TYPE, 7), (prop::FILL_COLOR, bgr(fill_blue)), (prop::FILL_BACK_COLOR, bgr(back_blue))];
    props.push((prop::FILL_FOCUS, focus as u32));
    if let Some(v) = shade {
        props.push((prop::FILL_SHADE_TYPE, v));
    }
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), fopt(&props), anchor(800, 800, 4000, 2400)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    let p = crate::import(&bytes).unwrap();
    let scheme = p.masters[0].scheme();
    let shape = p.slides[0].shapes.iter().find(|s| s.fill.is_some()).unwrap();
    let Some(Fill::Gradient(g)) = &shape.fill else { panic!("not a gradient: {:?}", shape.fill) };
    g.stops
        .iter()
        .map(|s| {
            let c = s.color.resolve(&scheme, None);
            assert_eq!((c.r, c.g), (0, 0));
            (s.pos, c.b)
        })
        .collect()
}

/// The blue values of the first half (positions 0 ..= 0.5 in steps of 1/16).
fn first_half(list: &[(f64, u8)]) -> Vec<u8> {
    assert_eq!(list.len(), 17, "{list:?}");
    (0..=8)
        .map(|k| {
            let (pos, b) = list[k];
            assert!((pos - f64::from(k as u8) / 16.0).abs() < 1e-9, "{list:?}");
            b
        })
        .collect()
}

#[test]
fn bit3_eases_in_gamma_light_mid_tones() {
    // 25108336f7-like background: back 71 at the edges, fill 153 in the middle.
    let s = blues(153, 71, -50, Some(0x4000_000B));
    assert_eq!(first_half(&s), vec![71, 77, 90, 106, 121, 134, 144, 151, 153]);
    assert_eq!(s[16].1, 71);
}

#[test]
fn bit3_eases_in_gamma_light_dark_edge() {
    let s = blues(153, 14, -50, Some(0x4000_000B));
    assert_eq!(first_half(&s), vec![14, 38, 67, 91, 112, 129, 142, 150, 153]);
}

#[test]
fn missing_shade_type_eases_like_bit3() {
    // 1079626171-like background: black edges, pure blue middle, no fillShadeType anywhere.
    let s = blues(255, 0, -50, None);
    assert_eq!(first_half(&s), vec![0, 61, 110, 151, 186, 215, 236, 250, 255]);
    assert_eq!(s.iter().filter(|(p, _)| (p - 0.5).abs() < 1e-9).count(), 1, "the middle stop appears once");
}

#[test]
fn bit3_clear_keeps_srgb_smoothstep() {
    // 0x40000003 stays on plain sRGB values (measured separately).
    let s = blues(153, 14, -50, Some(0x4000_0003));
    let half = first_half(&s);
    assert!((83..=84).contains(&half[4]), "{half:?}");
    assert_eq!(half[2], 36);
}

#[test]
fn sigma_bit_clear_stays_linear_and_two_stop_unchanged() {
    assert_eq!(blues(153, 14, -50, Some(0x4000_0001)), vec![(0.0, 14), (0.5, 153), (1.0, 14)]);
    assert_eq!(blues(153, 14, 0, None), vec![(0.0, 14), (1.0, 153)]);
}
