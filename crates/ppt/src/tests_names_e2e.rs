//! Slide and master names end to end: the deck `super::streams` builds, with a same-sized
//! `SlideNameAtom` (CString, instance 3) put in place of one of its atoms.
#![allow(clippy::unwrap_used)]

use deckcraft_model::Presentation;

use super::{streams, utf16};

/// Replaces the first atom with `header` by a CString instance 3 holding `name` (same length).
fn named(doc: &mut [u8], header: [u8; 8], name: &str) {
    let at = doc.windows(8).position(|w| w == header).unwrap();
    let body = utf16(name);
    assert_eq!(body.len(), u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize);
    doc[at..at + 4].copy_from_slice(&[0x30, 0, 0xBA, 0x0F]);
    doc[at + 8..at + 8 + body.len()].copy_from_slice(&body);
}

fn import(doc: &[u8], cu: &[u8], pics: &[u8]) -> Presentation {
    crate::import(&crate::cfb::build(&[("Current User", cu), ("PowerPoint Document", doc), ("Pictures", pics)])).unwrap()
}

#[test]
fn slides_and_masters_keep_their_names() {
    let (cu, mut doc, pics) = streams(0xE391_C05F);
    let plain = import(&doc, &cu, &pics);
    assert_eq!(plain.slides[0].name, "");
    let default_master = plain.masters[0].name.clone();

    // The slide's SlideShowSlideInfoAtom (16 bytes) and the master's ColorSchemeAtom (32 bytes).
    named(&mut doc, [0, 0, 0xF9, 0x03, 0x10, 0, 0, 0], "Overview");
    named(&mut doc, [0x10, 0, 0xF0, 0x07, 0x20, 0, 0, 0], "Corporate Master");
    let p = import(&doc, &cu, &pics);
    assert_eq!(p.slides[0].name, "Overview");
    assert_eq!(p.masters[0].name, "Corporate Master");
    assert_ne!(default_master, "Corporate Master");
}
