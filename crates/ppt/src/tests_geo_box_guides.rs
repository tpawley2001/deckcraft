//! Acceptance tests: a `.ppt` freeform whose guide formulas take `geoRight`/`geoBottom` ([MS-ODRAW]
//! 2.2.59, 2.3.6) is evaluated in a box with the shape's own aspect ratio, as PowerPoint draws it: a
//! title band stored on a 1000 × 1000 box but drawn 8:1 wide ends in a half circle of radius half its
//! height (measured from PowerPoint's PDF export of such a band), not in an ellipse over the whole shape.
#![allow(clippy::unwrap_used)]

use super::*;
use crate::record::Rec;
use crate::record::build::atom;

const GUIDES: u16 = 0x0156;

fn props(entries: &[(u16, u32)], complex: &[u8]) -> Vec<u8> {
    let mut b = vec![];
    for (id, op) in entries {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&op.to_le_bytes());
    }
    b.extend_from_slice(complex);
    atom(crate::doc::rt::FOPT, entries.len() as u16, &b)
}

fn array(size: u16, elems: &[u8]) -> Vec<u8> {
    let n = (elems.len() / usize::from(size)) as u16;
    [&n.to_le_bytes()[..], &n.to_le_bytes(), &size.to_le_bytes(), elems].concat()
}

fn g(n: u32) -> u32 {
    0x8000_0000 | n
}

fn stored(simple: &[(u16, u32)], pts: &[(u32, u32)], segs: &[u16], gs: &[(u16, u16, u16, u16)]) -> Vec<u8> {
    let v = array(8, &pts.iter().flat_map(|(x, y)| [x.to_le_bytes(), y.to_le_bytes()].concat()).collect::<Vec<u8>>());
    let s = array(2, &segs.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>());
    let mut entries = simple.to_vec();
    entries.push((0x8000 | prop::VERTICES, v.len() as u32));
    entries.push((0x8000 | prop::SEGMENT_INFO, s.len() as u32));
    let mut complex = [v, s].concat();
    if !gs.is_empty() {
        let gd = array(
            8,
            &gs.iter().flat_map(|(a, b, c, d)| [a.to_le_bytes(), b.to_le_bytes(), c.to_le_bytes(), d.to_le_bytes()].concat()).collect::<Vec<u8>>(),
        );
        entries.push((0x8000 | GUIDES, gd.len() as u32));
        complex.extend_from_slice(&gd);
    }
    props(&entries, &complex)
}

/// All (x, y) points named in `d`, in order (every command's numbers taken in pairs).
fn points(d: &str) -> Vec<(f64, f64)> {
    let ns: Vec<f64> = d.split_whitespace().filter_map(|t| t.parse::<f64>().ok()).collect();
    ns.chunks(2).filter(|c| c.len() == 2).map(|c| (c[0], c[1])).collect()
}

/// The pill-ended band: g0 = geoRight, g1 = geoBottom, g2 = g0 - g1, g3 = g1 / 2, g4 = g0 - g3;
/// moveTo (0,0), clockwiseArcTo box (g2,0)-(g0,g1) from (g4,0) to (g4,g1), lineTo (0,g1), close.
fn pill() -> Vec<u8> {
    stored(
        &[(prop::GEO_RIGHT, 1000), (prop::GEO_BOTTOM, 1000)],
        &[(0, 0), (g(2), 0), (g(0), g(1)), (g(4), 0), (g(4), g(1)), (0, g(1))],
        &[0x4000, 0xA504, 0x0001, 0x6001, 0x8000],
        &[(0x2000, 0x0142, 0, 0), (0x2000, 0x0143, 0, 0), (0xA000, 0x0400, 0, 0x0401), (0x2001, 0x0401, 1, 2), (0xA000, 0x0400, 0, 0x0403)],
    )
}

fn path_of(t: &[u8], w: f64, h: f64) -> CustomPath {
    let mut p = Props::default();
    p.add_table(&Rec::at(t, 0).unwrap());
    let Geom::Custom { paths, .. } = geometry_in(0, &p, w, h) else { panic!("not custom") };
    paths.into_iter().next().unwrap()
}

#[test]
fn geo_box_guides_wide_band_keeps_the_shapes_aspect() {
    let p = path_of(&pill(), 800.0, 100.0);
    assert!((p.w / p.h - 8.0).abs() < 1e-6, "path box {} x {} should be 8:1 like the shape", p.w, p.h);
}

#[test]
fn geo_box_guides_wide_band_ends_in_a_half_circle() {
    let p = path_of(&pill(), 800.0, 100.0);
    let pts = points(&p.d);
    // In shape fractions: the arc starts 1/16 of the width (half the height) left of the right edge.
    let (sx, sy) = pts[1];
    assert!((sx / p.w - 0.9375).abs() < 1e-3 && (sy / p.h).abs() < 1e-3, "arc start {sx},{sy} in {} x {}: {}", p.w, p.h, p.d);
    // It reaches the right edge and comes back to the same x at the bottom.
    let max_x = pts.iter().map(|q| q.0).fold(f64::MIN, f64::max);
    assert!((max_x / p.w - 1.0).abs() < 2e-2, "rightmost {max_x} of {}: {}", p.w, p.d);
    assert!(pts.iter().any(|q| (q.0 / p.w - 0.9375).abs() < 1e-3 && (q.1 / p.h - 1.0).abs() < 1e-3), "arc end at bottom: {}", p.d);
    // Nothing of the curve lies left of the end circle's box (x < 7/8 of the width) except the straight edges.
    for (x, y) in &pts {
        let on_edge = (y / p.h).abs() < 1e-3 || (y / p.h - 1.0).abs() < 1e-3 || x.abs() < 1e-6;
        assert!(on_edge || x / p.w > 0.875 - 1e-3, "point {x},{y} outside the end circle: {}", p.d);
    }
}

#[test]
fn geo_box_guides_square_shape_is_unchanged() {
    // On a square shape the box is the stored 1000 x 1000 either way.
    let p = path_of(&pill(), 100.0, 100.0);
    assert_eq!((p.w, p.h), (1000.0, 1000.0));
}

#[test]
fn geo_box_guides_freeform_without_geo_guides_keeps_its_stored_box() {
    // A guide that takes only an adjust value: the stored box stays, whatever the shape's size.
    let t = stored(
        &[(prop::GEO_RIGHT, 1000), (prop::GEO_BOTTOM, 1000), (prop::ADJUST_VALUE, 250)],
        &[(0, 0), (g(0), 0), (g(0), 1000), (0, 1000)],
        &[0x4000, 0x0003, 0x6001, 0x8000],
        &[(0x2000, 0x0147, 0, 0)],
    );
    let p = path_of(&t, 800.0, 100.0);
    assert_eq!((p.w, p.h), (1000.0, 1000.0));
    assert_eq!(points(&p.d)[1], (250.0, 0.0));
}
