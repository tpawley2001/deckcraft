//! PowerPoint 95 & 97-2003 dual-format files: the PowerPoint 97 copy of the presentation lives in a
//! `PP97_DUALSTORAGE` storage under the root, next to PowerPoint 95 root streams we don't read.
#![allow(clippy::unwrap_used)]

use super::streams;
use crate::cfb::{CfbError, CompoundFile, build_with_storages};

const PLAIN: u32 = 0xE391_C05F;

/// Root streams as a PowerPoint 95 writer leaves them: a document stream with no UserEditAtom
/// (its first record claims more bytes than the stream holds) and a 10-byte current user.
fn ppt95_root() -> (Vec<u8>, Vec<u8>) {
    let mut doc = vec![0x0F, 0x00, 0xE8, 0x03, 0x00, 0x00, 0x00, 0x60];
    doc.extend((0..3000u32).map(|i| (i * 7 % 251) as u8));
    (b"\x00\x00\x01\x00\x02\x00\x03\x00\x04\x00".to_vec(), doc)
}

fn title_of(p: &deckcraft_model::Presentation) -> String {
    p.slides[0].title()
}

#[test]
fn a_dual_format_file_opens_from_its_97_copy() {
    let (cu95, doc95) = ppt95_root();
    let (cu, doc, pics) = streams(PLAIN);
    let f = build_with_storages(
        &[("PowerPoint Document", &doc95), ("Current User", &cu95)],
        &[("PP97_DUALSTORAGE", &[("PowerPoint Document", &doc), ("Current User", &cu), ("Pictures", &pics)])],
    );
    assert!(crate::sniff(&f));
    // Without the storage the same root streams are refused, as today.
    assert!(crate::import(&crate::cfb::build(&[("PowerPoint Document", &doc95), ("Current User", &cu95)])).is_err());
    let p = crate::import(&f).unwrap();
    assert_eq!(p.slides.len(), 1);
    assert_eq!(title_of(&p), "Hello\nWorld");
    assert_eq!(p.slides[0].notes.text(), "Say hello\nThen wave");
}

#[test]
fn the_storage_name_compares_case_insensitively() {
    let (cu95, doc95) = ppt95_root();
    let (cu, doc, _) = streams(PLAIN);
    let f = build_with_storages(
        &[("PowerPoint Document", &doc95), ("Current User", &cu95)],
        &[("pp97_DualStorage", &[("powerpoint document", &doc), ("CURRENT USER", &cu)])],
    );
    let p = crate::import(&f).unwrap();
    assert_eq!(title_of(&p), "Hello\nWorld");
}

#[test]
fn an_empty_or_damaged_storage_falls_back_to_the_root() {
    let (cu, doc, pics) = streams(PLAIN);
    let root: [(&str, &[u8]); 3] = [("PowerPoint Document", &doc), ("Current User", &cu), ("Pictures", &pics)];
    let empty = build_with_storages(&root, &[("PP97_DUALSTORAGE", &[])]);
    assert_eq!(title_of(&crate::import(&empty).unwrap()), "Hello\nWorld");
    let (cu95, doc95) = ppt95_root();
    let damaged = build_with_storages(&root, &[("PP97_DUALSTORAGE", &[("PowerPoint Document", &doc95), ("Current User", &cu95)])]);
    assert_eq!(title_of(&crate::import(&damaged).unwrap()), "Hello\nWorld");
}

#[test]
fn both_copies_damaged_is_an_error_not_a_panic() {
    let (cu95, doc95) = ppt95_root();
    let f = build_with_storages(
        &[("PowerPoint Document", &doc95), ("Current User", &cu95)],
        &[("PP97_DUALSTORAGE", &[("PowerPoint Document", &doc95[..40]), ("Current User", &cu95)])],
    );
    assert!(crate::import(&f).is_err());
    for at in (0..f.len()).step_by(61) {
        let mut c = f.clone();
        c[at] ^= 0xA5;
        let _ = crate::import(&c);
    }
}

#[test]
fn storage_streams_read_back() {
    let a: Vec<u8> = (0..5000u32).map(|i| (i % 253) as u8).collect();
    let f = build_with_storages(&[("Root One", b"r")], &[("Box", &[("Inner", &a), ("Small", b"hi")])]);
    let cf = CompoundFile::open(&f).unwrap();
    assert_eq!(cf.read_storage_stream("box", "inner").unwrap(), a);
    assert_eq!(cf.read_storage_stream("BOX", "Small").unwrap(), b"hi");
    assert_eq!(cf.read_root_stream("Root One").unwrap(), b"r");
    assert!(matches!(cf.read_storage_stream("Box", "Nope"), Err(CfbError::NotFound(_))));
    assert!(matches!(cf.read_storage_stream("Nope", "Inner"), Err(CfbError::NotFound(_))));
    // A stream is not a storage.
    assert!(matches!(cf.read_storage_stream("Root One", "Inner"), Err(CfbError::NotFound(_))));
}
