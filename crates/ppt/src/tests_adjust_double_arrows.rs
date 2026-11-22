//! .ppt double-headed block arrows (`msosptLeftRightArrow` 69, `msosptUpDownArrow` 70) keep their
//! legacy proportions: each head is 4320/21600 of the long side and the shaft half the short side by
//! default, mapped to DrawingML `leftRightArrow` / `upDownArrow` adjust values for the shape's size.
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
        Geom::Preset { name, adj } => (name, adj.iter().map(|v| (v * 1000.0).round() / 1000.0).collect()),
        g => panic!("type {shape_type}: not a preset: {g:?}"),
    }
}

#[test]
fn left_right_arrow_defaults_follow_the_legacy_shape() {
    let lr = |w, h| adj(69, &[], w, h);
    assert_eq!(lr(30.0, 30.0), ("leftRightArrow".into(), vec![50000.0, 20000.0]));
    assert_eq!(lr(48.0, 30.0), ("leftRightArrow".into(), vec![50000.0, 32000.0]));
    assert_eq!(lr(30.0, 60.0), ("leftRightArrow".into(), vec![50000.0, 20000.0]));
}

#[test]
fn left_right_arrow_stored_values_map_and_pin() {
    assert_eq!(adj(69, &[(ADJ1, 2160), (ADJ2, 7200)], 100.0, 50.0), ("leftRightArrow".into(), vec![33333.333, 20000.0]));
    assert_eq!(adj(69, &[(ADJ1, 12000)], 100.0, 100.0), ("leftRightArrow".into(), vec![50000.0, 50000.0]));
}

#[test]
fn up_down_arrow_defaults_and_stored_values() {
    assert_eq!(adj(70, &[], 30.0, 30.0), ("upDownArrow".into(), vec![50000.0, 20000.0]));
    assert_eq!(adj(70, &[], 30.0, 48.0), ("upDownArrow".into(), vec![50000.0, 32000.0]));
    assert_eq!(adj(70, &[(ADJ1, 7200), (ADJ2, 2160)], 50.0, 100.0), ("upDownArrow".into(), vec![33333.333, 20000.0]));
}
