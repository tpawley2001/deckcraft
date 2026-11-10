//! Grid spacing of the slide view: `GridSpacing10Atom` (0x040D) in the document's `___PPT10`
//! programmable tag ([MS-PPT] PP10DocBinaryTagExtension), kept as `p:gridSpacing`
//! (ECMA-376 Part 1 §19.2.2.5) for the `.pptx` writer.
#![allow(clippy::unwrap_used)]

use deckcraft_model::Presentation;

use super::file_with;
use crate::record::build::{atom, container};

const CSTRING: u16 = 0x0FBA;
const PROG_TAGS: u16 = 0x1388;
const PROG_BINARY_TAG: u16 = 0x138A;
const BINARY_TAG_DATA_BLOB: u16 = 0x138B;
const GRID_SPACING10: u16 = 0x040D;

fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// A programmable binary tag named `name` whose blob body is `records`.
fn tag(name: &str, records: &[Vec<u8>]) -> Vec<u8> {
    container(PROG_BINARY_TAG, 0, &[atom(CSTRING, 0, &utf16(name)), atom(BINARY_TAG_DATA_BLOB, 0, &records.concat())])
}

/// A `GridSpacing10Atom`, units of 1/589824 inch.
fn grid(x: i32, y: i32) -> Vec<u8> {
    let mut d = x.to_le_bytes().to_vec();
    d.extend_from_slice(&y.to_le_bytes());
    atom(GRID_SPACING10, 0, &d)
}

fn import(tags: &[Vec<u8>]) -> Presentation {
    crate::import(&file_with(&[container(PROG_TAGS, 0, tags)], &[])).unwrap()
}

/// `(cx, cy)` of the kept `p:gridSpacing`, if any.
fn spacing(p: &Presentation) -> Option<(i64, i64)> {
    let xml = p.view_props_kept.as_ref()?.grid_spacing.as_deref()?;
    assert!(xml.contains("gridSpacing"), "{xml}");
    let attr = |name: &str| -> i64 {
        let at = xml.find(&format!(" {name}=\"")).unwrap_or_else(|| panic!("{name} in {xml}")) + name.len() + 3;
        xml[at..].split('"').next().unwrap().parse().unwrap()
    };
    Some((attr("cx"), attr("cy")))
}

/// Guard: a deck without the atom keeps no grid spacing (the writer's default applies).
#[test]
fn no_atom_no_spacing() {
    assert_eq!(spacing(&crate::import(&file_with(&[], &[])).unwrap()), None);
    assert_eq!(spacing(&import(&[tag("___PPT10", &[atom(0x2EEA, 0, &[0; 4])])])), None);
}

/// 49152 is PowerPoint's default 1/12-inch grid; 46448 its metric 0.2 cm grid (corpus values).
#[test]
fn default_and_metric_grids_in_emu() {
    assert_eq!(spacing(&import(&[tag("___PPT10", &[grid(49152, 49152)])])), Some((76200, 76200)));
    assert_eq!(spacing(&import(&[tag("___PPT10", &[grid(46448, 46448)])])), Some((72008, 72008)));
}

#[test]
fn x_is_cx_and_y_is_cy() {
    assert_eq!(spacing(&import(&[tag("___PPT10", &[atom(0x2EEA, 0, &[0; 4]), grid(73728, 24773)])])), Some((114300, 38405)));
}

#[test]
fn bad_atoms_and_other_tags_are_ignored() {
    assert_eq!(spacing(&import(&[tag("___PPT10", &[grid(0, 49152)])])), None);
    assert_eq!(spacing(&import(&[tag("___PPT10", &[grid(49152, -5)])])), None);
    assert_eq!(spacing(&import(&[tag("___PPT10", &[atom(GRID_SPACING10, 0, &[0, 0xC0, 0, 0])])])), None);
    assert_eq!(spacing(&import(&[tag("___PPT9", &[grid(49152, 49152)])])), None);
}

/// Kept in the form the `.pptx` reader keeps it, so the writer emits it raw.
#[test]
fn kept_as_a_presentationml_element() {
    let p = import(&[tag("___PPT10", &[grid(46448, 46448)])]);
    let xml = p.view_props_kept.as_ref().unwrap().grid_spacing.clone().unwrap();
    assert!(xml.starts_with("<p:gridSpacing "), "{xml}");
    assert!(xml.contains("xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\""), "{xml}");
}
