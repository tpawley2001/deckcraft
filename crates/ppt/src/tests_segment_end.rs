//! Acceptance tests: a `.ppt` freeform keeps every sub-path after a path-end segment
//! (msopathEnd), and the noFill / noLine escapes apply to the sub-path they appear in
//! ([MS-ODRAW] 2.2.58 MSOPATHINFO).
#![allow(clippy::unwrap_used)]

use super::*;
use crate::record::Rec;
use crate::record::build::atom;
use deckcraft_geom::preset::FillMode;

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

/// Geometry box 1000 x 1000 with the given vertices and segments.
fn shape(pts: &[(u32, u32)], segs: &[u16]) -> Vec<u8> {
    let v = array(8, &pts.iter().flat_map(|(x, y)| [x.to_le_bytes(), y.to_le_bytes()].concat()).collect::<Vec<u8>>());
    let s = array(2, &segs.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>());
    let entries =
        [(prop::GEO_RIGHT, 1000), (prop::GEO_BOTTOM, 1000), (0x8000 | prop::VERTICES, v.len() as u32), (0x8000 | prop::SEGMENT_INFO, s.len() as u32)];
    props(&entries, &[v, s].concat())
}

fn paths(t: &[u8]) -> Vec<CustomPath> {
    let mut p = Props::default();
    p.add_table(&Rec::at(t, 0).unwrap());
    match geometry_in(0, &p, 600.0, 10.0) {
        Geom::Custom { paths, .. } => paths,
        other => panic!("expected stored geometry, got {other:?}"),
    }
}

/// Commands and numbers of a path's `d`.
fn cmds(d: &str) -> Vec<(char, Vec<f64>)> {
    let mut out: Vec<(char, Vec<f64>)> = vec![];
    for tok in d.split_whitespace() {
        match tok.parse::<f64>() {
            Ok(n) => out.last_mut().unwrap().1.push(n),
            Err(_) => out.push((tok.chars().next().unwrap(), vec![])),
        }
    }
    out
}

fn kinds(d: &str) -> String {
    cmds(d).iter().map(|c| c.0).collect()
}

/// The real master rule: a filled bar without outline, END, then a stroked line along the top.
#[test]
fn second_sub_path_after_end_is_kept_and_no_line_applies_to_the_first_only() {
    let t = shape(&[(0, 0), (585, 0), (585, 1000), (0, 1000), (0, 0), (1000, 0)], &[0x4000, 0x0003, 0xAB00, 0x6001, 0x8000, 0x4000, 0x0001, 0x8000]);
    let ps = paths(&t);
    assert_eq!(ps.len(), 2, "{ps:?}");
    assert_eq!(kinds(&ps[0].d), "MLLLZ", "{}", ps[0].d);
    assert!(!ps[0].stroke, "noLine escape: bar has no outline");
    assert_eq!(ps[0].fill, FillMode::Norm);
    assert_eq!(kinds(&ps[1].d), "ML", "{}", ps[1].d);
    let c = cmds(&ps[1].d);
    assert_eq!(c[0].1, vec![0.0, 0.0]);
    assert_eq!(c[1].1, vec![1000.0, 0.0]);
    assert!(ps[1].stroke, "the second sub-path keeps its line");
    for p in &ps {
        assert_eq!((p.w, p.h), (1000.0, 1000.0));
    }
}

/// noFill (escape 0xA) affects only its own sub-path.
#[test]
fn no_fill_escape_applies_to_its_sub_path() {
    let t = shape(
        &[(0, 0), (500, 0), (500, 500), (600, 600), (900, 600), (900, 900)],
        &[0x4000, 0x0002, 0xAA00, 0x6001, 0x8000, 0x4000, 0x0002, 0x6001, 0x8000],
    );
    let ps = paths(&t);
    assert_eq!(ps.len(), 2, "{ps:?}");
    assert_eq!(ps[0].fill, FillMode::None);
    assert!(ps[0].stroke);
    assert_eq!(ps[1].fill, FillMode::Norm);
    assert!(ps[1].stroke);
    assert_eq!(kinds(&ps[1].d), "MLLZ", "{}", ps[1].d);
}

/// A single path with a trailing END still yields exactly one path (no empty extra path).
#[test]
fn single_path_with_trailing_end_is_one_path() {
    let t = shape(&[(0, 0), (1000, 0), (1000, 1000)], &[0x4000, 0x0002, 0x6001, 0x8000]);
    let ps = paths(&t);
    assert_eq!(ps.len(), 1, "{ps:?}");
    assert_eq!(kinds(&ps[0].d), "MLLZ");
    assert!(ps[0].stroke);
    assert_eq!(ps[0].fill, FillMode::Norm);
}
