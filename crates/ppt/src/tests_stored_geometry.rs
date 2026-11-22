//! Acceptance tests: a `.ppt` shape whose type is a preset but which stores its own geometry
//! (`pVertices`/`pSegmentInfo`, often with `pGuides`) draws that stored geometry, with guide
//! references, guide formulas and arc escapes resolved ([MS-ODRAW] 2.2.58, 2.2.59, 2.3.6).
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

/// The props of a FOPT record built by [`props`] or [`stored`].
fn load(t: &[u8]) -> Props<'_> {
    let mut p = Props::default();
    p.add_table(&Rec::at(t, 0).unwrap());
    p
}

fn array(size: u16, elems: &[u8]) -> Vec<u8> {
    let n = (elems.len() / usize::from(size)) as u16;
    [&n.to_le_bytes()[..], &n.to_le_bytes(), &size.to_le_bytes(), elems].concat()
}

/// A 32-bit vertex coordinate that refers to guide `n`.
fn g(n: u32) -> u32 {
    0x8000_0000 | n
}

fn verts32(pts: &[(u32, u32)]) -> Vec<u8> {
    array(8, &pts.iter().flat_map(|(x, y)| [x.to_le_bytes(), y.to_le_bytes()].concat()).collect::<Vec<u8>>())
}

fn segs(s: &[u16]) -> Vec<u8> {
    array(2, &s.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>())
}

/// Guides as (sgf with its fCalculatedParam flags, param1, param2, param3).
fn guides(gs: &[(u16, u16, u16, u16)]) -> Vec<u8> {
    array(8, &gs.iter().flat_map(|(a, b, c, d)| [a.to_le_bytes(), b.to_le_bytes(), c.to_le_bytes(), d.to_le_bytes()].concat()).collect::<Vec<u8>>())
}

/// A shape's props: simple entries, then the vertices, segments and (optional) guides.
fn stored(simple: &[(u16, u32)], v: Vec<u8>, s: Vec<u8>, gd: Option<Vec<u8>>) -> Vec<u8> {
    let mut entries = simple.to_vec();
    entries.push((0x8000 | prop::VERTICES, v.len() as u32));
    entries.push((0x8000 | prop::SEGMENT_INFO, s.len() as u32));
    let mut complex = [v, s].concat();
    if let Some(gd) = gd {
        entries.push((0x8000 | GUIDES, gd.len() as u32));
        complex.extend_from_slice(&gd);
    }
    props(&entries, &complex)
}

/// `d` as commands with their numbers, dropping zero-length `L` segments.
fn parse(d: &str) -> Vec<(char, Vec<f64>)> {
    let mut out: Vec<(char, Vec<f64>)> = vec![];
    for tok in d.split_whitespace() {
        match tok.parse::<f64>() {
            Ok(n) => out.last_mut().unwrap().1.push(n),
            Err(_) => out.push((tok.chars().next().unwrap(), vec![])),
        }
    }
    let mut cur = (f64::NAN, f64::NAN);
    let mut kept = vec![];
    for (c, ns) in out {
        if c == 'L' && (ns[0] - cur.0).abs() < 0.01 && (ns[1] - cur.1).abs() < 0.01 {
            continue;
        }
        if ns.len() >= 2 {
            cur = (ns[ns.len() - 2], ns[ns.len() - 1]);
        }
        kept.push((c, ns));
    }
    kept
}

fn close(got: &[f64], want: &[f64], tol: f64) -> bool {
    got.len() == want.len() && got.iter().zip(want).all(|(a, b)| (a - b).abs() <= tol)
}

fn custom(geom: Geom) -> CustomPath {
    match geom {
        Geom::Custom { paths, .. } => paths.into_iter().next().unwrap(),
        other => panic!("expected the stored geometry, got {other:?}"),
    }
}

const K: f64 = 0.552_284_749_8 * 500.0;

/// The corpus band shape (type 100, msosptNotchedCircularArrow, with stored geometry): a box with
/// a half-round right end. g0 = geoRight, g1 = geoBottom, g2 = g0 - g1, g3 = g1 * 1 / 2,
/// g4 = g0 - g3; M (0,0), clockwiseArcTo box (g2,0)-(g0,g1) from (g4,0) to (g4,g1), L (0,g1), Z.
#[test]
fn stored_geometry_beats_the_preset_with_guides_and_a_clockwise_arc() {
    let gd = guides(&[
        (0x2000, 0x0142, 0, 0),      // g0 = geoRight + 0 - 0
        (0x2000, 0x0143, 0, 0),      // g1 = geoBottom
        (0xA000, 0x0400, 0, 0x0401), // g2 = g0 + 0 - g1
        (0x2001, 0x0401, 1, 2),      // g3 = g1 * 1 / 2
        (0xA000, 0x0400, 0, 0x0403), // g4 = g0 + 0 - g3
    ]);
    let v = verts32(&[(0, 0), (g(2), 0), (g(0), g(1)), (g(4), 0), (g(4), g(1)), (0, g(1))]);
    // moveTo, clockwiseArcTo (escape 5, 4 points), lineTo, close, end
    let s = segs(&[0x4000, 0xA504, 0x0001, 0x6001, 0x8000]);
    let t = stored(&[(prop::GEO_RIGHT, 2000), (prop::GEO_BOTTOM, 1000)], v, s, Some(gd));
    let p = load(&t);
    let path = custom(geometry_in(100, &p, 9.33, 0.96));
    assert_eq!((path.w, path.h), (2000.0, 1000.0));
    let cmds = parse(&path.d);
    let kinds: String = cmds.iter().map(|c| c.0).collect();
    assert_eq!(kinds, "MLCCLZ", "{}", path.d);
    assert!(close(&cmds[0].1, &[0.0, 0.0], 0.01), "{}", path.d);
    assert!(close(&cmds[1].1, &[1500.0, 0.0], 0.01), "{}", path.d);
    // Quarter circles of radius 500 about (1500, 500), clockwise on screen (y down): via the right.
    assert!(close(&cmds[2].1, &[1500.0 + K, 0.0, 2000.0, 500.0 - K, 2000.0, 500.0], 0.5), "{}", path.d);
    assert!(close(&cmds[3].1, &[2000.0, 500.0 + K, 1500.0 + K, 1000.0, 1500.0, 1000.0], 0.5), "{}", path.d);
    assert!(close(&cmds[4].1, &[0.0, 1000.0], 0.01), "{}", path.d);
}

/// arcTo (escape 3) runs counter-clockwise on screen: from the top of the circle via its left.
#[test]
fn arc_to_runs_counter_clockwise() {
    let v = verts32(&[(1500, 0), (1000, 0), (2000, 1000), (1500, 0), (1500, 1000)]);
    let s = segs(&[0x4000, 0xA304, 0x6001, 0x8000]);
    let t = stored(&[(prop::GEO_RIGHT, 2000), (prop::GEO_BOTTOM, 1000)], v, s, None);
    let p = load(&t);
    let path = custom(geometry_in(100, &p, 2.0, 1.0));
    let cmds = parse(&path.d);
    let kinds: String = cmds.iter().map(|c| c.0).collect();
    assert_eq!(kinds, "MCCZ", "{}", path.d);
    assert!(close(&cmds[1].1, &[1500.0 - K, 0.0, 1000.0, 500.0 - K, 1000.0, 500.0], 0.5), "{}", path.d);
    assert!(close(&cmds[2].1, &[1000.0, 500.0 + K, 1500.0 - K, 1000.0, 1500.0, 1000.0], 0.5), "{}", path.d);
}

/// Guide formulas: product, mid, min, max, if, sum over geo values, adjust values and guides.
#[test]
fn guide_formulas_resolve() {
    let gd = guides(&[
        (0x2001, 0x0142, 1, 4),           // g0 = geoRight * 1 / 4 = 500
        (0x6002, 0x0400, 0x0143, 0),      // g1 = mid(g0, geoBottom) = 750
        (0x6004, 0x0400, 0x0401, 0),      // g2 = min(g0, g1) = 500
        (0x6005, 0x0400, 0x0401, 0),      // g3 = max(g0, g1) = 750
        (0xE006, 0x0147, 0x0400, 0x0401), // g4 = if adjust > 0 then g0 else g1 = 500
        (0xE000, 0x0147, 0x0401, 0x0400), // g5 = adjust + g1 - g0 = 550
        (0xE006, 0x0148, 0x0400, 0x0401), // g6 = if adjust2 (-5) > 0 then g0 else g1 = 750
    ]);
    let v = verts32(&[(g(0), 0), (g(1), g(5)), (g(2), g(3)), (g(4), 1000), (g(6), 1000)]);
    let s = segs(&[0x4000, 0x0004, 0x8000]);
    let t = stored(
        &[(prop::GEO_RIGHT, 2000), (prop::GEO_BOTTOM, 1000), (prop::ADJUST_VALUE, 300), (prop::ADJUST2_VALUE, (-5i32) as u32)],
        v,
        s,
        Some(gd),
    );
    let p = load(&t);
    let path = custom(geometry_in(100, &p, 2.0, 1.0));
    let cmds = parse(&path.d);
    let pts: Vec<Vec<f64>> = cmds.iter().map(|c| c.1.clone()).collect();
    let kinds: String = cmds.iter().map(|c| c.0).collect();
    assert_eq!(kinds, "MLLLL", "{}", path.d);
    let want = [[500.0, 0.0], [750.0, 550.0], [500.0, 750.0], [500.0, 1000.0], [750.0, 1000.0]];
    for (got, want) in pts.iter().zip(want) {
        assert!(close(got, &want, 0.01), "{}", path.d);
    }
}

/// 16-bit vertices without guides: still the stored geometry, not the preset.
#[test]
fn stored_geometry_without_guides_beats_the_preset() {
    let v =
        array(4, &[(0i16, 100i16), (50, 0), (100, 100)].iter().flat_map(|(x, y)| [x.to_le_bytes(), y.to_le_bytes()].concat()).collect::<Vec<u8>>());
    let s = segs(&[0x4000, 0x0002, 0x6001, 0x8000]);
    let t = stored(&[(prop::GEO_RIGHT, 100), (prop::GEO_BOTTOM, 100)], v, s, None);
    let p = load(&t);
    assert_eq!(custom(geometry_in(100, &p, 1.0, 1.0)).d, "M 0 100 L 50 0 L 100 100 Z");
}

/// Without stored geometry the preset mapping is unchanged.
#[test]
fn presets_without_stored_geometry_are_unchanged() {
    assert!(matches!(geometry_in(100, &Props::default(), 1.0, 1.0), Geom::Preset { ref name, .. } if name == "cloud"));
    assert!(matches!(geometry_in(99, &Props::default(), 1.0, 1.0), Geom::Preset { ref name, .. } if name == "circularArrow"));
    let t = props(&[(prop::ADJUST_VALUE, 5400)], &[]);
    let p = load(&t);
    assert_eq!(geometry_in(2, &p, 1.0, 1.0), Geom::Preset { name: "roundRect".into(), adj: vec![25000.0] });
}
