//! .ppt elbow and curved connectors keep their adjust values ([MS-ODRAW] adjustValue 0x0147,
//! adjust2Value 0x0148, adjust3Value 0x0149: signed, in 21600ths of the shape's own (unrotated)
//! width or height) as DrawingML `avLst` values (100000ths). A corpus org chart's bentConnector3
//! stores 953 (4.4 %): PowerPoint draws its middle segment 4.4 % along the connector (the bus just above
//! the child boxes); we dropped it and drew the bus at 50 %.

use crate::draw::Props;
use crate::geom::geometry_in;
use crate::record::Rec;
use crate::record::build::atom;
use deckcraft_model::Geom;

const ADJ1: u16 = 0x0147;
const ADJ2: u16 = 0x0148;
const ADJ3: u16 = 0x0149;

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

/// An absent avLst and DrawingML's defaults draw the same: accept either.
fn defaults(got: &[f64], want: &[f64]) -> bool {
    got.is_empty() || got == want
}

#[test]
fn bent_connector3_keeps_its_middle_segment() {
    // 953 / 21600 * 100000 = 4412.037; the adjust2/adjust3 values it also stores are not used by bentConnector3.
    assert_eq!(adj(34, &[(ADJ1, 953), (ADJ2, 26738), (ADJ3, -77268)], 184.7, 294.0), ("bentConnector3".into(), vec![4412.037]));
    // Negative and past-the-end values are kept (the segment may run outside the box).
    assert_eq!(adj(34, &[(ADJ1, -5400)], 100.0, 50.0), ("bentConnector3".into(), vec![-25000.0]));
    assert_eq!(adj(34, &[(ADJ1, 32400)], 100.0, 50.0), ("bentConnector3".into(), vec![150000.0]));
}

#[test]
fn bent_connector4_and_5_keep_every_adjust() {
    assert_eq!(adj(35, &[(ADJ1, 2700), (ADJ2, 18900)], 100.0, 100.0), ("bentConnector4".into(), vec![12500.0, 87500.0]));
    assert_eq!(adj(36, &[(ADJ1, 5400), (ADJ2, 10800), (ADJ3, 16200)], 100.0, 100.0), ("bentConnector5".into(), vec![25000.0, 50000.0, 75000.0]));
}

#[test]
fn curved_connector3_keeps_its_middle() {
    assert_eq!(adj(38, &[(ADJ1, 4320)], 100.0, 100.0), ("curvedConnector3".into(), vec![20000.0]));
}

#[test]
fn connectors_without_adjust_values_keep_the_defaults() {
    let (name, got) = adj(34, &[], 100.0, 50.0);
    assert_eq!(name, "bentConnector3");
    assert!(defaults(&got, &[50000.0]), "{got:?}");
    let (_, got) = adj(35, &[], 100.0, 50.0);
    assert!(defaults(&got, &[50000.0, 50000.0]), "{got:?}");
    // Connectors without adjust handles take none.
    assert_eq!(adj(32, &[(ADJ1, 953)], 100.0, 50.0).1, Vec::<f64>::new());
    assert_eq!(adj(33, &[(ADJ1, 953)], 100.0, 50.0).1, Vec::<f64>::new());
}
