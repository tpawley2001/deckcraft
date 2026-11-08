//! A `.ppt` deck's notes master and handout master survive Save As `.pptx` and reopening.
#![allow(clippy::unwrap_used)]

use deckcraft_model::PhType;

use super::{anchor, drawing, fsp, le32, placeholder, streams, text_box};
use crate::doc::rt;
use crate::record::Records;
use crate::record::build::{atom, container};

fn ph(spid: u32, kind: u8, tlrb: (i16, i16, i16, i16), text: &str) -> Vec<u8> {
    container(rt::SP_CONTAINER, 0, &[fsp(1, spid, 0xA00), anchor(tlrb.0, tlrb.1, tlrb.2, tlrb.3), placeholder(kind), text_box(4, text, &[])])
}

fn deck() -> Vec<u8> {
    let (cu, doc, pics) = streams(0xE391_C05F);
    let parts: Vec<_> = Records::new(&doc).collect();
    let raw = |i: usize| doc[parts[i].offset..parts[i].offset + 8 + parts[i].data.len()].to_vec();
    let mut document = raw(0);
    document[40..44].copy_from_slice(&5u32.to_le_bytes());
    document[44..48].copy_from_slice(&6u32.to_le_bytes());
    let notes = container(
        rt::NOTES,
        0,
        &[
            atom(rt::NOTES_ATOM, 0, &le32(&[0, 0])),
            drawing(None, &[ph(4097, 0x05, (450, 720, 3600, 2600), ""), ph(4098, 0x06, (2900, 720, 3600, 5000), "Notes")]),
        ],
    );
    let handout = container(rt::HANDOUT, 0, &[drawing(None, &[ph(5121, 0x0A, (0, 0, 2000, 300), "Header")])]);
    let mut stream = vec![];
    let mut offsets = vec![];
    for part in [document, raw(1), raw(2), raw(3), notes, handout] {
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
    crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &stream), ("Pictures", &pics)])
}

#[test]
fn notes_and_handout_masters_survive_a_pptx_round_trip() {
    let p = deckcraft_engine::cmd::file::open_presentation("Masters.ppt", &deck()).unwrap();
    let bytes = deckcraft_engine::cmd::file::save_bytes(&p, "pptx").unwrap();
    let back = deckcraft_engine::cmd::file::open_presentation("Masters.pptx", &bytes).unwrap();
    let nm = back.notes_master.as_deref().expect("notes master");
    assert!(nm.shapes.iter().any(|s| s.ph.as_ref().is_some_and(|p| p.kind == PhType::SlideImage)));
    assert!(nm.shapes.iter().any(|s| s.ph.as_ref().is_some_and(|p| p.kind == PhType::Body)));
    let hm = back.handout_master.as_deref().expect("handout master");
    assert!(hm.shapes.iter().any(|s| s.ph.as_ref().is_some_and(|p| p.kind == PhType::Header)));
    assert_eq!(back.slides.len(), 1);
}
