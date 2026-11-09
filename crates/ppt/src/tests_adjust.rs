//! .ppt preset adjust values ([MS-ODRAW] adjustValue 0x0147 / adjust2Value 0x0148) mapped to DrawingML
//! `avLst` values for the shape's size. Expected values computed from the OfficeArt and DrawingML
//! shape definitions (see the task spec table).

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
fn triangle_apex() {
    assert_eq!(adj(5, &[], 100.0, 100.0), ("triangle".into(), vec![50000.0]));
    assert_eq!(adj(5, &[(ADJ1, 0)], 100.0, 50.0), ("triangle".into(), vec![0.0]));
    assert_eq!(adj(5, &[(ADJ1, 5400)], 300.0, 100.0), ("triangle".into(), vec![25000.0]));
}

#[test]
fn parallelogram_and_hexagon_offsets_scale_with_aspect() {
    assert_eq!(adj(7, &[], 200.0, 100.0), ("parallelogram".into(), vec![50000.0]));
    assert_eq!(adj(7, &[(ADJ1, 10800)], 100.0, 100.0), ("parallelogram".into(), vec![50000.0]));
    assert_eq!(adj(7, &[], 100.0, 200.0), ("parallelogram".into(), vec![25000.0]));
    assert_eq!(adj(9, &[], 100.0, 100.0), ("hexagon".into(), vec![25000.0]));
    assert_eq!(adj(9, &[], 200.0, 100.0), ("hexagon".into(), vec![50000.0]));
}

#[test]
fn right_arrow_uses_officeart_defaults() {
    // Default OfficeArt arrow: head from x=16200 (a quarter of the width), shaft half the height.
    assert_eq!(adj(13, &[], 100.0, 100.0), ("rightArrow".into(), vec![50000.0, 25000.0]));
    assert_eq!(adj(13, &[(ADJ1, 10800), (ADJ2, 2700)], 200.0, 100.0), ("rightArrow".into(), vec![75000.0, 100000.0]));
    assert_eq!(adj(13, &[(ADJ1, 18900), (ADJ2, 0)], 100.0, 200.0), ("rightArrow".into(), vec![100000.0, 12500.0]));
}

#[test]
fn left_down_up_arrows() {
    assert_eq!(adj(66, &[], 300.0, 100.0), ("leftArrow".into(), vec![50000.0, 75000.0]));
    assert_eq!(adj(67, &[], 100.0, 200.0), ("downArrow".into(), vec![50000.0, 50000.0]));
    assert_eq!(adj(68, &[(ADJ1, 10800), (ADJ2, 8100)], 100.0, 100.0), ("upArrow".into(), vec![25000.0, 50000.0]));
}

#[test]
fn rounded_rectangle_unchanged_and_degenerate_sizes_are_finite() {
    assert_eq!(adj(2, &[(ADJ1, 5400)], 100.0, 100.0), ("roundRect".into(), vec![25000.0]));
    for (w, h) in [(0.0, 0.0), (0.0, 100.0), (-5.0, 10.0), (f64::NAN, 1.0)] {
        let (_, v) = adj(13, &[(ADJ1, 30000), (ADJ2, -400)], w, h);
        assert!(v.iter().all(|x| x.is_finite()), "{w}x{h}: {v:?}");
    }
}
