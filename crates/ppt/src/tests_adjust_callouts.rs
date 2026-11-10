//! .ppt speech-bubble callouts (wedgeRect, wedgeRoundRect, wedgeEllipse, cloud): [MS-ODRAW] adjustValue /
//! adjust2Value (the tail tip in 21600 space, defaults 1350 / 25920) mapped to DrawingML adj1 / adj2 (the tip's
//! offset from the centre in 1/100000 of width / height). Expected values computed from the formula in the task
//! spec; the mapping was checked against PowerPoint's renders of real decks.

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
        Geom::Preset { name, adj } => (name, adj.iter().map(|v| (v * 1000.0).round() / 1000.0 + 0.0).collect()),
        g => panic!("type {shape_type}: not a preset: {g:?}"),
    }
}

#[test]
fn callouts_without_adjust_values_use_the_officeart_default_tip() {
    assert_eq!(adj(61, &[], 100.0, 100.0), ("wedgeRectCallout".into(), vec![-43750.0, 70000.0]));
    assert_eq!(adj(62, &[], 300.0, 50.0), ("wedgeRoundRectCallout".into(), vec![-43750.0, 70000.0]));
    assert_eq!(adj(63, &[], 50.0, 200.0), ("wedgeEllipseCallout".into(), vec![-43750.0, 70000.0]));
    assert_eq!(adj(106, &[], 100.0, 100.0), ("cloudCallout".into(), vec![-43750.0, 70000.0]));
}

#[test]
fn callout_tips_follow_the_adjust_values_on_both_axes() {
    assert_eq!(adj(61, &[(ADJ1, 1698), (ADJ2, 40550)], 1736725.0, 517525.0), ("wedgeRectCallout".into(), vec![-42138.889, 137731.481]));
    assert_eq!(adj(62, &[(ADJ1, -24733), (ADJ2, 1486)], 100.0, 100.0), ("wedgeRoundRectCallout".into(), vec![-164504.63, -43120.37]));
    assert_eq!(adj(63, &[(ADJ1, -22500), (ADJ2, 49556)], 400.0, 100.0), ("wedgeEllipseCallout".into(), vec![-154166.667, 179425.926]));
    assert_eq!(adj(106, &[(ADJ2, 24141)], 7543800.0, 1295400.0), ("cloudCallout".into(), vec![-43750.0, 61763.889]));
    assert_eq!(adj(106, &[(ADJ1, -56188), (ADJ2, -40712)], 100.0, 100.0), ("cloudCallout".into(), vec![-310129.63, -238481.481]));
}

#[test]
fn callout_tips_at_the_centre_and_edges() {
    assert_eq!(adj(61, &[(ADJ1, 10800), (ADJ2, 10800)], 100.0, 100.0), ("wedgeRectCallout".into(), vec![0.0, 0.0]));
    assert_eq!(adj(63, &[(ADJ1, 21600), (ADJ2, 0)], 100.0, 30.0), ("wedgeEllipseCallout".into(), vec![50000.0, -50000.0]));
}

#[test]
fn the_balloon_shape_is_unchanged() {
    assert_eq!(adj(17, &[(ADJ1, 1698), (ADJ2, 40550)], 100.0, 100.0), ("wedgeRoundRectCallout".into(), vec![]));
}
