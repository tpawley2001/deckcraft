//! .ppt preset adjust values for octagon, plaque, bevel, donut, cube, homePlate and chevron ([MS-ODRAW]
//! adjustValue 0x0147) mapped to DrawingML `avLst` values. Expected values computed from the OfficeArt
//! and DrawingML shape definitions (see the task spec table).

use crate::draw::Props;
use crate::geom::geometry_in;
use crate::record::Rec;
use crate::record::build::atom;
use deckcraft_model::Geom;

const ADJ1: u16 = 0x0147;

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
fn corner_cut_shapes_use_the_officeart_default() {
    assert_eq!(adj(10, &[], 100.0, 100.0), ("octagon".into(), vec![29287.037]));
    assert_eq!(adj(21, &[], 200.0, 100.0), ("plaque".into(), vec![16666.667]));
    assert_eq!(adj(84, &[], 100.0, 300.0), ("bevel".into(), vec![12500.0]));
    assert_eq!(adj(23, &[], 100.0, 100.0), ("donut".into(), vec![25000.0]));
    assert_eq!(adj(16, &[], 100.0, 50.0), ("cube".into(), vec![25000.0]));
}

#[test]
fn corner_cut_shapes_scale_and_clamp() {
    assert_eq!(adj(10, &[(ADJ1, 3000)], 100.0, 100.0), ("octagon".into(), vec![13888.889]));
    assert_eq!(adj(10, &[(ADJ1, 10800)], 300.0, 100.0), ("octagon".into(), vec![50000.0]));
    assert_eq!(adj(10, &[(ADJ1, -50)], 100.0, 100.0), ("octagon".into(), vec![0.0]));
    assert_eq!(adj(21, &[(ADJ1, 7200)], 100.0, 100.0), ("plaque".into(), vec![33333.333]));
    assert_eq!(adj(84, &[(ADJ1, 12000)], 100.0, 100.0), ("bevel".into(), vec![50000.0]));
    assert_eq!(adj(23, &[(ADJ1, 1080)], 100.0, 100.0), ("donut".into(), vec![5000.0]));
    assert_eq!(adj(16, &[(ADJ1, 21600)], 100.0, 100.0), ("cube".into(), vec![100000.0]));
    assert_eq!(adj(16, &[(ADJ1, 30000)], 100.0, 100.0), ("cube".into(), vec![100000.0]));
}

#[test]
fn chevron_and_pentagon_point_depth_follows_aspect() {
    for (t, name) in [(55u16, "chevron"), (15, "homePlate")] {
        assert_eq!(adj(t, &[], 100.0, 100.0), (name.into(), vec![25000.0]));
        assert_eq!(adj(t, &[], 200.0, 100.0), (name.into(), vec![50000.0]));
        assert_eq!(adj(t, &[], 100.0, 200.0), (name.into(), vec![25000.0]));
        assert_eq!(adj(t, &[(ADJ1, 10800)], 300.0, 100.0), (name.into(), vec![150000.0]));
        assert_eq!(adj(t, &[(ADJ1, 5400)], 300.0, 100.0), (name.into(), vec![225000.0]));
        assert_eq!(adj(t, &[(ADJ1, 21600)], 100.0, 100.0), (name.into(), vec![0.0]));
        assert_eq!(adj(t, &[(ADJ1, -100)], 100.0, 100.0), (name.into(), vec![100000.0]));
    }
}

#[test]
fn new_shapes_degenerate_sizes_are_finite() {
    for t in [10u16, 15, 16, 21, 23, 55, 84] {
        for (w, h) in [(0.0, 0.0), (0.0, 100.0), (-5.0, 10.0), (f64::NAN, 1.0)] {
            let (_, v) = adj(t, &[(ADJ1, 30000)], w, h);
            assert_eq!(v.len(), 1, "type {t} {w}x{h}");
            assert!(v.iter().all(|x| x.is_finite()), "type {t} {w}x{h}: {v:?}");
        }
    }
}
