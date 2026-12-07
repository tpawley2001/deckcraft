//! WordArt warp adjust values: `adjustValue` (0x0147) on a WordArt shape (types 136..=175) is the
//! warp handle in 21600 units; for the Fade, Slant, Inflate/Deflate, Can and Plain warps the
//! DrawingML guide is the same fraction in 1/100000 (`round(v * 100000 / 21600)`). Measured: a
//! Fade Up WordArt with adjustValue 2158 is drawn by PowerPoint with its top edge inset 9.7% of the
//! box width on each side.
#![allow(clippy::unwrap_used)]

use deckcraft_model::Presentation;

use super::{MASTER_ID, anchor, drawing, fsp, slide_atom, streams_with_slide, utf16};
use crate::doc::rt;
use crate::record::build::{atom, container};

const COMPLEX: u16 = 0x8000;
const ADJUST_VALUE: u16 = 0x0147;
const GTEXT_UNICODE: u16 = 0x00C0;
const GTEXT_BOOLS: u16 = 0x00FF;
/// fUsefGtext | fGtext.
const HAS_GTEXT: u32 = (1 << 30) | (1 << 14);

/// One WordArt shape of `shape_type` saying "Ahoy" with an optional raw `adjustValue`.
fn import(shape_type: u16, adjust: Option<i32>) -> Presentation {
    let mut t = utf16("Ahoy");
    t.extend_from_slice(&[0, 0]);
    let mut entries: Vec<(u16, u32)> = vec![];
    if let Some(a) = adjust {
        entries.push((ADJUST_VALUE, u32::from_ne_bytes(a.to_ne_bytes())));
    }
    entries.push((GTEXT_UNICODE | COMPLEX, t.len() as u32));
    entries.push((GTEXT_BOOLS, HAS_GTEXT));
    let mut b = vec![];
    for (id, op) in &entries {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&op.to_le_bytes());
    }
    b.extend_from_slice(&t);
    let fopt = atom(rt::FOPT, entries.len() as u16, &b);
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(shape_type, 2050, 0xA00), fopt, anchor(800, 800, 4000, 2400)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn warp_of(shape_type: u16, adjust: Option<i32>) -> (Option<String>, Vec<f64>) {
    let p = import(shape_type, adjust);
    let body = p.slides[0].shapes[0].text.as_ref().expect("WordArt text is imported");
    assert_eq!(body.text(), "Ahoy");
    (body.body.warp.clone(), body.body.warp_adj.clone())
}

fn assert_adj(shape_type: u16, adjust: i32, warp: &str, want: f64) {
    let (got_warp, adj) = warp_of(shape_type, Some(adjust));
    assert_eq!(got_warp.as_deref(), Some(warp));
    assert_eq!(adj.len(), 1, "type {shape_type} adjust {adjust}: warp_adj {adj:?}, want [{want}]");
    assert!((adj[0] - want).abs() <= 1.0, "type {shape_type} adjust {adjust}: warp_adj {adj:?}, want [{want}]");
}

#[test]
fn fade_up_keeps_its_adjust() {
    assert_adj(170, 2158, "textFadeUp", 9991.0);
}

#[test]
fn slant_up_keeps_its_adjust() {
    assert_adj(172, 6924, "textSlantUp", 32056.0);
}

#[test]
fn deflate_keeps_its_adjust() {
    assert_adj(161, 5665, "textDeflate", 26227.0);
}

#[test]
fn can_down_keeps_its_adjust() {
    assert_adj(175, 7200, "textCanDown", 33333.0);
    assert_adj(175, 3231, "textCanDown", 14958.0);
    assert_adj(175, 0, "textCanDown", 0.0);
}

#[test]
fn plain_keeps_its_adjust() {
    assert_adj(136, 5400, "textPlain", 25000.0);
}

#[test]
fn no_adjust_keeps_the_preset_default() {
    let (warp, adj) = warp_of(170, None);
    assert_eq!(warp.as_deref(), Some("textFadeUp"));
    assert!(adj.is_empty(), "warp_adj {adj:?}");
}

#[test]
fn arch_angle_is_not_converted() {
    // Arch Up's handle is an angle (16.16 degrees), not a 21600 coordinate: keep the default.
    let (warp, adj) = warp_of(144, Some(-11_177_037));
    assert_eq!(warp.as_deref(), Some("textArchUp"));
    assert!(adj.is_empty(), "warp_adj {adj:?}");
}
