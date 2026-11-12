//! `TextMasterStyle9Atom` levels with and without the per-level `lstLvl` field ([MS-PPT]
//! `TextMasterStyle9Atom`): PowerPoint 2003 writes HalfBody (7) and QuarterBody (8) records without it,
//! byte for byte like its Body (1) record.
#![allow(clippy::unwrap_used)]

use super::{Pf9, master_levels};

/// A `TextPFException9` with picture bullet 0, no auto-number, scheme (3, 1), then an empty
/// `TextCFException9`.
fn picture_level() -> Vec<u8> {
    let mut v = 0x0380_0000u32.to_le_bytes().to_vec();
    v.extend_from_slice(&0i16.to_le_bytes());
    v.extend_from_slice(&0u16.to_le_bytes());
    v.extend_from_slice(&3u16.to_le_bytes());
    v.extend_from_slice(&1i16.to_le_bytes());
    v.extend_from_slice(&0u32.to_le_bytes());
    v
}

/// Empty PF9 and CF9 masks.
fn empty_level() -> Vec<u8> {
    vec![0; 8]
}

/// Five levels as PowerPoint 2003 writes them: no level fields, 58 bytes.
fn no_level_fields() -> Vec<u8> {
    let mut d = 5u16.to_le_bytes().to_vec();
    d.extend(picture_level());
    d.extend(picture_level());
    for _ in 0..3 {
        d.extend(empty_level());
    }
    assert_eq!(d.len(), 58);
    d
}

fn picture() -> Pf9 {
    Pf9 { has_auto_number: Some(false), scheme: Some((3, 1)), blip: Some(0) }
}

#[test]
fn half_body_without_level_fields_keeps_its_picture_bullets() {
    let l = master_levels(&no_level_fields(), 7);
    assert_eq!(l.len(), 5, "{l:?}");
    assert_eq!(l[0], picture());
    assert_eq!(l[1], picture());
    assert_eq!(l[2], Pf9::default());
}

#[test]
fn quarter_body_without_level_fields_keeps_its_picture_bullets() {
    let l = master_levels(&no_level_fields(), 8);
    assert_eq!(l.len(), 5, "{l:?}");
    assert_eq!((l[0], l[1]), (picture(), picture()));
}

#[test]
fn body_without_level_fields_is_unchanged() {
    let l = master_levels(&no_level_fields(), 1);
    assert_eq!(l.len(), 5);
    assert_eq!(l[0], picture());
}

#[test]
fn half_body_with_level_fields_still_reads_them() {
    let level = |auto: u16| {
        let mut v = (1u32 << 25).to_le_bytes().to_vec();
        v.extend_from_slice(&auto.to_le_bytes());
        v.extend_from_slice(&0u32.to_le_bytes());
        v
    };
    let mut d = 2u16.to_le_bytes().to_vec();
    for (i, a) in [(0u16, 1u16), (1, 0)] {
        d.extend_from_slice(&i.to_le_bytes());
        d.extend(level(a));
    }
    let l = master_levels(&d, 7);
    assert_eq!(l.len(), 2);
    assert_eq!(l[0].has_auto_number, Some(true));
    assert_eq!(l[1].has_auto_number, Some(false));
}
