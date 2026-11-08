//! Drawing guides and snap settings of the slide view (`SlideViewInfoContainer` in the
//! `DocInfoListContainer`, [MS-PPT] 2.4.21).
#![allow(clippy::unwrap_used)]

use deckcraft_model::{DrawGuide, Presentation};

use super::super::le32;
use super::file_with;
use crate::record::build::{atom, container};

/// A `GuideAtom`: type 0 horizontal / 1 vertical, position in master units.
fn guide(kind: u32, pos: i32) -> Vec<u8> {
    atom(0x03FB, 7, &le32(&[kind, pos as u32]))
}

/// A `SlideViewInfoContainer` (instance 0 slide view, 1 notes view).
fn view(instance: u16, snap: Option<[u8; 3]>, guides: &[Vec<u8>]) -> Vec<u8> {
    let mut kids = vec![];
    kids.extend(snap.map(|s| atom(0x03FE, 0, &s)));
    kids.extend_from_slice(guides);
    container(0x03FA, instance, &kids)
}

fn import(views: &[Vec<u8>]) -> Presentation {
    let list = container(0x07D0, 0, views);
    crate::import(&file_with(&[list], &[])).unwrap()
}

fn g(vertical: bool, pos: f64) -> DrawGuide {
    DrawGuide { vertical, pos }
}

fn snap(p: &Presentation) -> (Option<bool>, Option<bool>) {
    p.view_props_kept.as_ref().map_or((None, None), |v| (v.snap_to_grid, v.snap_to_objects))
}

/// Guard: no view records, nothing set.
#[test]
fn no_view_records() {
    let p = crate::import(&file_with(&[], &[])).unwrap();
    assert!(p.guides.is_empty());
    assert_eq!(snap(&p), (None, None));
}

#[test]
fn slide_view_guides_in_points() {
    let p = import(&[view(0, None, &[guide(1, 2880), guide(0, 1620), guide(0, -800)])]);
    assert_eq!(p.guides, vec![g(true, 360.0), g(false, 202.5), g(false, -100.0)]);
}

#[test]
fn bad_and_notes_guides_are_skipped() {
    let mut nine: Vec<Vec<u8>> = (0..9).map(|i| guide(1, i * 80)).collect();
    nine.push(guide(2, 100)); // unknown type
    nine.push(guide(0, 40_000)); // out of range
    nine.push(guide(0, -20_000)); // out of range
    nine.push(atom(0x03FB, 7, &[1, 0, 0, 0])); // short
    let p = import(&[view(1, None, &[guide(0, 800)]), view(0, None, &nine)]);
    let want: Vec<DrawGuide> = (0..8i32).map(|i| g(true, f64::from(i) * 10.0)).collect();
    assert_eq!(p.guides, want, "the notes view's guide and all bad ones skipped, eight vertical kept");
}

#[test]
fn snap_settings() {
    assert_eq!(snap(&import(&[view(0, Some([0, 1, 0]), &[])])), (Some(true), Some(false)));
    assert_eq!(snap(&import(&[view(0, Some([0xFF, 0, 1]), &[])])), (Some(false), Some(true)));
    // The notes view's atom is not the slide view's.
    assert_eq!(snap(&import(&[view(1, Some([0, 1, 1]), &[])])), (None, None));
}

/// Guides and snap settings survive saving as `.pptx` and opening that again.
#[test]
fn guides_and_snap_survive_a_pptx_round_trip() {
    let p = import(&[view(0, Some([0, 1, 1]), &[guide(1, 2880), guide(0, 1620)])]);
    let bytes = deckcraft_engine::cmd::file::save_bytes(&p, "pptx").unwrap();
    let back = deckcraft_engine::cmd::file::open_presentation("Guides.pptx", &bytes).unwrap();
    assert_eq!(back.guides, vec![g(true, 360.0), g(false, 202.5)]);
    assert_eq!(snap(&back), (Some(true), Some(true)));
}
