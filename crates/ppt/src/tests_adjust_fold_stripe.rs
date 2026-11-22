//! .ppt folded corners (`msosptFoldedCorner` 65) and striped right arrows (`msosptStripedRightArrow` 93)
//! keep their legacy proportions: the fold is (21600 - adjust) / 21600 of the shorter side (default 18900,
//! measured against PowerPoint), and the striped arrow maps like the plain right arrow (type 13).
//! Expected values computed from the OfficeArt and DrawingML shape definitions (see the task spec table).
#![allow(clippy::unwrap_used)]

use crate::draw::Props;
use crate::geom::geometry_in;
use crate::record::Rec;
use crate::record::build::atom;
use deckcraft_model::Geom;

const ADJ1: u16 = 0x0147;
const ADJ2: u16 = 0x0148;

fn table(entries: &[(u16, i32)]) -> Vec<u8> {
    let mut b = vec![];
    for (id, v) in entries {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&v.to_le_bytes());
    }
    atom(crate::doc::rt::FOPT, entries.len() as u16, &b)
}

fn adj(shape_type: u16, entries: &[(u16, i32)], w: f64, h: f64) -> (String, Vec<f64>) {
    let rec = table(entries);
    let mut p = Props::default();
    p.add_table(&Rec::at(&rec, 0).unwrap());
    match geometry_in(shape_type, &p, w, h) {
        g => panic!("type {shape_type}: not a preset: {g:?}"),
    }
}
        Geom::Preset { name, adj } => (name, adj.iter().map(|v| (v * 1000.0).round() / 1000.0).collect()),

#[test]
fn folded_corner_default_fold_is_an_eighth_of_the_shorter_side() {
    assert_eq!(adj(65, &[], 93.4, 117.8), ("foldedCorner".into(), vec![12500.0]));
}

#[test]
fn folded_corner_stored_values_map_and_pin() {
    assert_eq!(adj(65, &[(ADJ1, 16200)], 100.0, 50.0), ("foldedCorner".into(), vec![25000.0]));
    assert_eq!(adj(65, &[(ADJ1, 0)], 50.0, 50.0), ("foldedCorner".into(), vec![50000.0]));
    assert_eq!(adj(65, &[(ADJ1, 30000)], 50.0, 50.0), ("foldedCorner".into(), vec![0.0]));
}

#[test]
fn striped_right_arrow_maps_like_the_right_arrow() {
    assert_eq!(adj(93, &[], 100.0, 50.0), ("stripedRightArrow".into(), vec![50000.0, 50000.0]));
    assert_eq!(adj(93, &[], 50.0, 50.0), ("stripedRightArrow".into(), vec![50000.0, 25000.0]));
    assert_eq!(adj(93, &[(ADJ1, 10800), (ADJ2, 8100)], 60.0, 30.0), ("stripedRightArrow".into(), vec![25000.0, 100000.0]));
}
