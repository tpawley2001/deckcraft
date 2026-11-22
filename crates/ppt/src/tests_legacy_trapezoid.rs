//! .ppt trapezoids (`msosptTrapezoid`, type 8) are wide at the top and inset at the bottom by the
//! adjust value (21600 space, in the width; default 5400), the vertical mirror of DrawingML's
//! `trapezoid` preset. Measured on PowerPoint's PDF of a real deck (see the task spec).
#![allow(clippy::unwrap_used)]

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

/// The polygon's vertices as fractions of the shape box, sorted.
fn vertices(entries: &[(u16, i32)], w: f64, h: f64) -> Vec<(i64, i64)> {
    let rec = table(entries);
    let mut props = Props::default();
    props.add_table(&Rec::at(&rec, 0).unwrap());
    let Geom::Custom { paths, .. } = geometry_in(8, &props, w, h) else { panic!("not a custom geometry") };
    assert_eq!(paths.len(), 1, "one closed polygon");
    let p = &paths[0];
    assert!(p.stroke);
    let nums: Vec<f64> =
        p.d.split(|c: char| c.is_ascii_alphabetic() || c.is_whitespace() || c == ',').filter(|s| !s.is_empty()).map(|s| s.parse().unwrap()).collect();
    assert_eq!(nums.len(), 8, "four vertices: {}", p.d);
    assert!(p.d.trim_end().ends_with('Z'), "closed: {}", p.d);
    let mut v: Vec<(i64, i64)> = nums.chunks(2).map(|c| ((c[0] / p.w * 1000.0).round() as i64, (c[1] / p.h * 1000.0).round() as i64)).collect();
    v.sort_unstable();
    v
}

#[test]
fn default_trapezoid_is_wide_at_the_top() {
    // 5400 / 21600 = a quarter of the width in from each bottom corner, whatever the aspect.
    assert_eq!(vertices(&[], 95.6, 42.0), vec![(0, 0), (250, 1000), (750, 1000), (1000, 0)]);
    assert_eq!(vertices(&[], 40.0, 100.0), vec![(0, 0), (250, 1000), (750, 1000), (1000, 0)]);
}

#[test]
fn stored_inset_and_pins() {
    assert_eq!(vertices(&[(ADJ1, 2160)], 100.0, 50.0), vec![(0, 0), (100, 1000), (900, 1000), (1000, 0)]);
    // Past the middle: pinned to a point at the bottom centre; negative: a rectangle.
    assert_eq!(vertices(&[(ADJ1, 15000)], 100.0, 50.0), vec![(0, 0), (500, 1000), (500, 1000), (1000, 0)]);
    assert_eq!(vertices(&[(ADJ1, -500)], 100.0, 50.0), vec![(0, 0), (0, 1000), (1000, 0), (1000, 1000)]);
}
