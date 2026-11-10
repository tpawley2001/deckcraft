//! WordArt letter spacing: `gtextSpacing` (0x00C4, [MS-ODRAW] 2.3.22.4) is a 16.16 ratio of normal
//! spacing. PowerPoint draws each letter at its normal advance plus (ratio − 1) × font size points
//! (measured: Arial Black 24pt, ratio 1.2001 -> 4.8pt after every character), so the run's character
//! spacing (`RunProps::spacing`, `a:rPr/@spc`) is (ratio − 1) × size.
#![allow(clippy::unwrap_used)]

use deckcraft_model::Presentation;

use super::{MASTER_ID, anchor, drawing, fsp, slide_atom, streams_with_slide, utf16};
use crate::doc::rt;
use crate::record::build::{atom, container};

const COMPLEX: u16 = 0x8000;
const GTEXT_UNICODE: u16 = 0x00C0;
const GTEXT_SIZE: u16 = 0x00C3;
const GTEXT_SPACING: u16 = 0x00C4;
const GTEXT_BOOLS: u16 = 0x00FF;
/// fUsefGtext | fGtext.
const HAS_GTEXT: u32 = (1 << 30) | (1 << 14);
/// msosptTextPlainText.
const PLAIN_TEXT: u16 = 136;

fn fopt_complex(entries: &[(u16, u32)], complex: &[u8]) -> Vec<u8> {
    let mut b = vec![];
    for (id, op) in entries {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&op.to_le_bytes());
    }
    b.extend_from_slice(complex);
    atom(rt::FOPT, entries.len() as u16, &b)
}

/// One plain-text WordArt shape saying "Ahoy" with optional `gtextSize` (points) and raw
/// `gtextSpacing`.
fn import(size_pt: Option<u32>, spacing: Option<u32>) -> Presentation {
    let mut t = utf16("Ahoy");
    t.extend_from_slice(&[0, 0]);
    let mut entries = vec![(GTEXT_UNICODE | COMPLEX, t.len() as u32)];
    if let Some(s) = size_pt {
        entries.push((GTEXT_SIZE, s << 16));
    }
    if let Some(sp) = spacing {
        entries.push((GTEXT_SPACING, sp));
    }
    entries.push((GTEXT_BOOLS, HAS_GTEXT));
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(PLAIN_TEXT, 2050, 0xA00), fopt_complex(&entries, &t), anchor(800, 800, 4000, 2400)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn spacing_of(p: &Presentation) -> Option<f64> {
    let body = p.slides[0].shapes[0].text.as_ref().expect("WordArt text is imported");
    assert_eq!(body.text(), "Ahoy");
    body.paragraphs[0].runs[0].props.spacing
}

fn assert_spacing(got: Option<f64>, want: f64) {
    let got = got.unwrap_or_else(|| panic!("expected spacing {want}, got None"));
    assert!((got - want).abs() < 0.005, "spacing {got}, want {want}");
}

#[test]
fn wordart_spacing_absent_is_normal() {
    assert_eq!(spacing_of(&import(Some(24), None)), None);
}

#[test]
fn wordart_spacing_one_is_normal() {
    assert_eq!(spacing_of(&import(Some(24), Some(0x0001_0000))), None);
}

#[test]
fn wordart_spacing_loose_adds_a_fifth_of_the_size() {
    // 0x0001333A = 1.2001 (as stored by PowerPoint for "loose"); measured 4.8pt at 24pt.
    assert_spacing(spacing_of(&import(Some(24), Some(0x0001_333A))), 4.80);
}

#[test]
fn wordart_spacing_tight_is_negative() {
    // 0x0000CCCD = 0.8 ("tight") at 32pt.
    assert_spacing(spacing_of(&import(Some(32), Some(0x0000_CCCD))), -6.40);
}

#[test]
fn wordart_spacing_uses_the_default_size() {
    // No gtextSize: the 36pt default.
    assert_spacing(spacing_of(&import(None, Some(0x0001_333A))), 7.20);
}
