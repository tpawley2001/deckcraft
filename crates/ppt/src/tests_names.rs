//! `SlideNameAtom` ([MS-PPT] 2.5.17): CString (0x0FBA) instance 3, a direct child of the container.
#![allow(clippy::unwrap_used)]

use crate::record::Rec;
use crate::record::build::{atom, container};

const SLIDE: u16 = 0x03EE;
const MAIN_MASTER: u16 = 0x03F8;
const CSTRING: u16 = 0x0FBA;
const PROG_TAGS: u16 = 0x1388;

fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn name_of(kind: u16, kids: &[Vec<u8>]) -> Option<String> {
    let mut all = vec![atom(0x03EF, 0, &[0; 24])];
    all.extend_from_slice(kids);
    let bytes = container(kind, 0, &all);
    super::slide_name(&Rec::at(&bytes, 0).unwrap())
}

#[test]
fn the_instance_3_cstring_names_slides_and_masters() {
    assert_eq!(name_of(SLIDE, &[atom(CSTRING, 3, &utf16("Agenda"))]).as_deref(), Some("Agenda"));
    assert_eq!(name_of(MAIN_MASTER, &[atom(CSTRING, 3, &utf16("Office Theme"))]).as_deref(), Some("Office Theme"));
    // The first one wins; trailing NULs and an odd last byte are dropped.
    let mut odd = utf16("Résumé\0");
    odd.push(0x41);
    assert_eq!(name_of(SLIDE, &[atom(CSTRING, 3, &odd), atom(CSTRING, 3, &utf16("Second"))]).as_deref(), Some("Résumé"));
}

#[test]
fn other_instances_nested_strings_and_blanks_are_no_name() {
    assert_eq!(name_of(SLIDE, &[atom(CSTRING, 0, &utf16("___PPT10"))]), None);
    assert_eq!(name_of(SLIDE, &[container(PROG_TAGS, 0, &[atom(CSTRING, 3, &utf16("Nested"))])]), None);
    assert_eq!(name_of(SLIDE, &[atom(CSTRING, 3, &utf16("   "))]), None);
    assert_eq!(name_of(SLIDE, &[atom(CSTRING, 3, &[])]), None);
    assert_eq!(name_of(SLIDE, &[]), None);
}

#[test]
fn long_names_are_cut_to_1024_units() {
    let long = "x".repeat(5000);
    assert_eq!(name_of(SLIDE, &[atom(CSTRING, 3, &utf16(&long))]).map(|n| n.encode_utf16().count()), Some(1024));
}
