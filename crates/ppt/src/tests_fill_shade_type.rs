//! Sigma shading of .ppt mirrored linear gradients ([MS-ODRAW] 2.3.7 fillShadeType 0x019C, bit 1
//! fShadeSigma). Measured from PowerPoint's PDF export: each half of a gradient whose fillFocus lies
//! strictly between -100 and 100 (not 0) ramps from the edge colour to the focus colour as
//! sin(pi*t/2) when bit 3 (0x8) is also set (0x4000000B), and as the S-curve 3t^2 - 2t^3 when it is
//! clear (0x40000003, the usual document default). Without the property, or without the sigma bit,
//! the blend stays linear.
#![allow(clippy::unwrap_used)]

use deckcraft_model::style::Fill;

use super::{MASTER_ID, anchor, drawing, fopt, fsp, slide_atom, streams_with_slide};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::container;

const FILL: u32 = 0x0099_0000; // rgb(0, 0, 153)
const BACK: u32 = 0x000E_0000; // rgb(0, 0, 14)

/// (position, blue) of the only shape's gradient stops; red and green must stay 0.
fn stops(focus: i32, shade: Option<u32>) -> Vec<(f64, u8)> {
    let mut props = vec![(prop::FILL_BOOLS, 0x0010_0010), (prop::FILL_TYPE, 7), (prop::FILL_COLOR, FILL), (prop::FILL_BACK_COLOR, BACK)];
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
    let list: Vec<(f64, u8)> = g
        .stops
        .iter()
        .map(|s| {
            let c = s.color.resolve(&scheme, None);
            assert_eq!((c.r, c.g, c.a), (0, 0, 255));
            (s.pos, c.b)
        })
        .collect();
    assert!(list.windows(2).all(|w| w[0].0 <= w[1].0), "positions run forward: {list:?}");
    list
}

fn blue_at(list: &[(f64, u8)], pos: f64) -> u8 {
    list.iter().find(|(p, _)| (p - pos).abs() < 1e-9).unwrap_or_else(|| panic!("no stop at {pos}: {list:?}")).1
}

#[test]
fn sigma_eases_negative_focus() {
    {
        let shade = 0x4000_000B;
        let s = stops(-50, Some(shade));
        assert_eq!(s.len(), 17, "{s:?}");
        assert_eq!(blue_at(&s, 0.0), 14);
        assert_eq!(blue_at(&s, 0.0625), 41);
        assert_eq!(blue_at(&s, 0.25), 112);
        assert_eq!(blue_at(&s, 0.5), 153);
        assert_eq!(blue_at(&s, 0.75), 112);
        assert_eq!(blue_at(&s, 1.0), 14);
        assert_eq!(s.iter().filter(|(p, _)| (p - 0.5).abs() < 1e-9).count(), 1, "the middle stop appears once");
    }
}

#[test]
fn without_sigma_stays_linear() {
    for shade in [None, Some(0x4000_0001)] {
        assert_eq!(stops(-50, shade), vec![(0.0, 14), (0.5, 153), (1.0, 14)], "{shade:?}");
    }
}

#[test]
fn sigma_eases_positive_focus_toward_back_colour() {
    let s = stops(50, Some(0x4000_000B));
    assert_eq!(s.len(), 17);
    assert_eq!(blue_at(&s, 0.0), 153);
    assert_eq!(blue_at(&s, 0.25), 55);
    assert_eq!(blue_at(&s, 0.5), 14);
    assert_eq!(blue_at(&s, 1.0), 153);
}

#[test]
fn two_stop_gradients_are_unchanged() {
    assert_eq!(stops(0, Some(0x4000_000B)), vec![(0.0, 14), (1.0, 153)]);
    assert_eq!(stops(100, Some(0x4000_000B)), vec![(0.0, 153), (1.0, 14)]);
}

#[test]
fn sigma_follows_an_off_centre_focus() {
    let s = stops(-30, Some(0x4000_000B));
    assert_eq!(s.len(), 17);
    assert_eq!(blue_at(&s, 0.3), 153);
    assert_eq!(blue_at(&s, 0.15), 112);
    assert_eq!(blue_at(&s, 1.0), 14);
}

#[test]
fn sigma_without_bit3_uses_smoothstep() {
    let s = stops(-50, Some(0x4000_0003));
    assert_eq!(s.len(), 17, "{s:?}");
    assert_eq!(blue_at(&s, 0.0), 14);
    assert_eq!(blue_at(&s, 0.0625), 20);
    assert_eq!(blue_at(&s, 0.125), 36);
    assert!((83..=84).contains(&blue_at(&s, 0.25)), "{s:?}");
    assert_eq!(blue_at(&s, 0.375), 131);
    assert_eq!(blue_at(&s, 0.5), 153);
    assert_eq!(blue_at(&s, 0.625), 131);
    assert_eq!(blue_at(&s, 0.9375), 20);
    assert_eq!(blue_at(&s, 1.0), 14);
}

#[test]
fn sigma_without_bit3_uses_smoothstep_positive_focus() {
    let s = stops(50, Some(0x4000_0003));
    assert_eq!(s.len(), 17);
    assert_eq!(blue_at(&s, 0.0), 153);
    // edge 153 -> centre 14: 153 - 139 * smoothstep(0.25) = 153 - 139 * 0.15625
    assert_eq!(blue_at(&s, 0.125), 131);
    assert_eq!(blue_at(&s, 0.5), 14);
    assert_eq!(blue_at(&s, 1.0), 153);
}

#[test]
fn sin_curve_kept_when_bit3_set() {
    let s = stops(-50, Some(0x4000_000B));
    assert_eq!(blue_at(&s, 0.0625), 41);
    let t = stops(-50, Some(0x4000_0003));
    assert!(blue_at(&t, 0.0625) < blue_at(&s, 0.0625), "S-curve stays nearer the edge colour: {t:?}");
}
