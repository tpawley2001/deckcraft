//! The notes master and handout master of a `.ppt`: `DocumentAtom.notesMasterPersistIdRef` (offset 24)
//! and `handoutMasterPersistIdRef` (offset 28) ([MS-PPT] 2.4.2) name a `NotesContainer` (0x03F0, 2.5.6)
//! and a `HandoutContainer` (0x0FC9, 2.5.8) in the persist directory. Their drawings hold the
//! placeholders PowerPoint shows in Notes Master / Handout Master view ([MS-PPT] 2.13.21
//! PlaceholderEnum: 0x05 notes slide image, 0x06 notes body, 0x07 date, 0x08 slide number,
//! 0x09 footer, 0x0A header). Positions are master units (576 per inch), so points = units / 8.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{PhType, Presentation};

use super::{anchor, drawing, fsp, le32, placeholder, solid_background, streams, text_box};
use crate::doc::rt;
use crate::record::Records;
use crate::record::build::{atom, container};

const HANDOUT: u16 = 0x0FC9;

/// A placeholder rectangle of `kind` at (top, left, right, bottom) master units.
fn ph(spid: u32, kind: u8, tlrb: (i16, i16, i16, i16), text: &str) -> Vec<u8> {
    container(
        rt::SP_CONTAINER,
        0,
        &[fsp(1, spid, 0xA00), anchor(tlrb.0, tlrb.1, tlrb.2, tlrb.3), placeholder(kind), text_box(4, text, &[])],
    )
}

fn scheme() -> Vec<u8> {
    let s: Vec<u8> = [0xFFFFFFu32, 0x000000, 0x808080, 0x000000, 0x00CC00, 0x0000FF, 0x00FF00, 0xFF0000]
        .iter()
        .flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8, 0])
        .collect();
    atom(rt::COLOR_SCHEME, 1, &s)
}

fn notes_master() -> Vec<u8> {
    let shapes = [
        ph(4097, 0x0A, (0, 0, 2000, 300), "Header"),
        ph(4098, 0x07, (0, 2320, 4320, 300), "Date"),
        ph(4099, 0x05, (450, 720, 3600, 2600), ""),
        ph(4100, 0x06, (100, 200, 3000, 4000), "Click to edit Master text styles"),
        ph(4101, 0x09, (5460, 0, 2000, 5760), "Footer"),
        ph(4102, 0x08, (5460, 2320, 4320, 5760), "*"),
    ];
    container(
        rt::NOTES,
        0,
        &[atom(rt::NOTES_ATOM, 0, &le32(&[0, 0])), scheme(), drawing(Some(solid_background(0x00FF_FFFF)), &shapes)],
    )
}

fn handout_master() -> Vec<u8> {
    let shapes = [
        ph(5121, 0x0A, (0, 0, 2000, 300), "Header"),
        ph(5122, 0x07, (0, 2320, 4320, 300), "Date"),
        ph(5123, 0x09, (5460, 0, 2000, 5760), "Footer"),
        ph(5124, 0x08, (5460, 2320, 4320, 5760), "*"),
    ];
    container(HANDOUT, 0, &[scheme(), drawing(None, &shapes)])
}

/// The `super::streams` deck with the notes master as persist id 5 and the handout master as 6,
/// referenced from the `DocumentAtom` as `refs` (notes, handout); 0 = no reference.
fn deck(refs: (u32, u32)) -> Presentation {
    let (cu, doc, pics) = streams(0xE391_C05F);
    let parts: Vec<_> = Records::new(&doc).collect();
    let raw = |i: usize| doc[parts[i].offset..parts[i].offset + 8 + parts[i].data.len()].to_vec();
    let mut document = raw(0);
    // Document header (8) + DocumentAtom header (8) + 24 / + 28.
    assert_eq!(u16::from_le_bytes([document[10], document[11]]), rt::DOCUMENT_ATOM);
    document[40..44].copy_from_slice(&refs.0.to_le_bytes());
    document[44..48].copy_from_slice(&refs.1.to_le_bytes());
    let mut stream = vec![];
    let mut offsets = vec![];
    for part in [document, raw(1), raw(2), raw(3), notes_master(), handout_master()] {
        offsets.push(stream.len() as u32);
        stream.extend_from_slice(&part);
    }
    let dir_at = stream.len() as u32;
    let mut dir = vec![1u32 | (6 << 20)];
    dir.extend_from_slice(&offsets);
    stream.extend_from_slice(&atom(rt::PERSIST_DIRECTORY, 0, &le32(&dir)));
    let edit_at = stream.len() as u32;
    let mut edit = le32(&[0, 0x0300_03F4, 0, dir_at, 1, 7]);
    edit.extend_from_slice(&[0; 4]);
    stream.extend_from_slice(&atom(rt::USER_EDIT, 0, &edit));
    let mut cu = cu;
    cu[16..20].copy_from_slice(&edit_at.to_le_bytes());
    crate::import(&crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &stream), ("Pictures", &pics)])).unwrap()
}

fn kinds(m: &deckcraft_model::Master) -> Vec<PhType> {
    m.shapes.iter().filter_map(|s| s.ph.as_ref().map(|p| p.kind)).collect()
}

/// Guard: without references the deck has neither master (and still opens).
#[test]
fn no_references_no_notes_or_handout_master() {
    let p = deck((0, 0));
    assert!(p.notes_master.is_none());
    assert!(p.handout_master.is_none());
    assert_eq!(p.slides.len(), 1);
}

#[test]
fn the_notes_master_keeps_its_placeholders() {
    let p = deck((5, 0));
    let m = p.notes_master.as_deref().expect("a notes master");
    assert_eq!(kinds(m), [PhType::Header, PhType::Date, PhType::SlideImage, PhType::Body, PhType::Footer, PhType::SlideNum]);
    let body = m.shapes.iter().find(|s| s.ph.as_ref().is_some_and(|p| p.kind == PhType::Body)).unwrap();
    let x = body.xfrm.unwrap();
    // anchor top 100, left 200, right 3000, bottom 4000 master units -> points.
    assert_eq!((x.x, x.y, x.w, x.h), (25.0, 12.5, 350.0, 487.5));
    assert!(p.handout_master.is_none());
    // The slide's own notes are still read.
    assert!(!p.slides[0].notes.paragraphs.is_empty());
}

#[test]
fn the_handout_master_keeps_its_placeholders() {
    let p = deck((5, 6));
    let h = p.handout_master.as_deref().expect("a handout master");
    assert_eq!(kinds(h), [PhType::Header, PhType::Date, PhType::Footer, PhType::SlideNum]);
    let date = h.shapes.iter().find(|s| s.ph.as_ref().is_some_and(|p| p.kind == PhType::Date)).unwrap();
    let x = date.xfrm.unwrap();
    assert_eq!((x.x, x.y, x.w, x.h), (290.0, 0.0, 250.0, 37.5));
    assert!(p.notes_master.is_some());
}

/// A reference to a missing persist id or to a record of the wrong kind (the slide, id 3) is
/// ignored: no master, no panic, the deck still opens.
#[test]
fn bad_references_are_ignored() {
    for refs in [(99, 98), (3, 3), (6, 5)] {
        let p = deck(refs);
        assert!(p.notes_master.is_none(), "{refs:?}");
        assert!(p.handout_master.is_none(), "{refs:?}");
        assert_eq!(p.slides.len(), 1, "{refs:?}");
    }
}
