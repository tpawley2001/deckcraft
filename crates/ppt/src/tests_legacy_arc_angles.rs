//! Legacy .ppt arcs (`msosptArc`, shape type 19) with their own start and end angles (adjustValue 0x0147,
//! adjust2Value 0x0148, 16.16 fixed-point degrees, [MS-ODRAW] 2.4.24): the arc runs clockwise on screen
//! from the start angle to the end angle, and the anchor is the bounding box of the arc and its centre.
//! The 269.968 -> 90.828 case is a corpus title swoosh whose stored geoRight/geoBottom are 21912 x 43200.
#![allow(clippy::unwrap_used)]

use deckcraft_geom::preset::FillMode;
use deckcraft_model::{CustomPath, Geom};

use super::{MASTER_ID, anchor, drawing, fopt, fsp, slide_atom, streams_with_slide};
use crate::doc::rt;
use crate::draw::Props;
use crate::geom::geometry_in;
use crate::record::Rec;
use crate::record::build::{atom, container};

const ADJ1: u16 = 0x0147;
const ADJ2: u16 = 0x0148;

fn props(entries: &[(u16, u32)]) -> Props<'static> {
    let mut b = vec![];
    for (id, v) in entries {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&v.to_le_bytes());
    }
    let rec: &'static [u8] = Box::leak(atom(rt::FOPT, entries.len() as u16, &b).into_boxed_slice());
    let mut p = Props::default();
    p.add_table(&Rec::at(rec, 0).unwrap());
    p
}

fn deg(d: f64) -> u32 {
    ((d * 65536.0).round() as i32) as u32
}

/// Every point of a path's `d` (M/L/C/Z), control points included.
fn points(d: &str) -> Vec<(f64, f64)> {
    let nums: Vec<f64> = d.split_whitespace().filter(|t| !matches!(*t, "M" | "L" | "C" | "Z")).map(|t| t.parse().unwrap()).collect();
    nums.chunks(2).map(|c| (c[0], c[1])).collect()
}

fn paths(entries: &[(u16, u32)], w: f64, h: f64) -> (CustomPath, CustomPath) {
    match geometry_in(19, &props(entries), w, h) {
        Geom::Custom { paths, .. } => {
            let fill = paths.iter().find(|p| p.fill != FillMode::None && !p.stroke).unwrap().clone();
            let stroke = paths.iter().find(|p| p.stroke && p.fill == FillMode::None).unwrap().clone();
            (fill, stroke)
        }
        g => panic!("a .ppt arc should be custom geometry, got {g:?}"),
    }
}

fn near(a: (f64, f64), b: (f64, f64), tol: f64) -> bool {
    (a.0 - b.0).abs() <= tol && (a.1 - b.1).abs() <= tol
}

#[allow(clippy::type_complexity)]
fn check(entries: &[(u16, u32)], (w, h): (f64, f64), centre: (f64, f64), start: (f64, f64), end: (f64, f64), tol: f64, aligned: bool) {
    let (fill, stroke) = paths(entries, w, h);
    assert!(!stroke.d.contains('Z'), "the stroked arc is open: {}", stroke.d);
    let s = points(&stroke.d);
    assert!(near(s[0], start, tol), "{entries:?}: start {:?}, expected {start:?}", s[0]);
    assert!(near(*s.last().unwrap(), end, tol), "{entries:?}: end {:?}, expected {end:?}", s.last());
    let f = points(&fill.d);
    assert!(near(f[0], centre, tol), "{entries:?}: centre {:?}, expected {centre:?}", f[0]);
    assert!(fill.d.ends_with('Z'), "the wedge is closed: {}", fill.d);
    if aligned {
        let fold = |g: fn(f64, f64) -> f64, i: bool| {
            f.iter().map(|p| if i { p.1 } else { p.0 }).fold(if g(0.0, 1.0) == 0.0 { f64::MAX } else { f64::MIN }, g)
        };
        let bbox = (fold(f64::min, false), fold(f64::min, true), fold(f64::max, false), fold(f64::max, true));
        assert!(near((bbox.0, bbox.1), (0.0, 0.0), tol) && near((bbox.2, bbox.3), (w, h), tol), "{entries:?}: wedge box {bbox:?} is not 0,0-{w},{h}");
    }
}

#[test]
fn default_angles_are_unchanged() {
    check(&[], (100.0, 100.0), (0.0, 100.0), (0.0, 0.0), (100.0, 100.0), 0.05, true);
}

#[test]
fn right_half_ellipse_spans_the_box() {
    check(&[(ADJ1, deg(270.0)), (ADJ2, deg(90.0))], (100.0, 200.0), (0.0, 100.0), (0.0, 0.0), (0.0, 200.0), 0.05, true);
    let (_, stroke) = paths(&[(ADJ1, deg(270.0)), (ADJ2, deg(90.0))], 100.0, 200.0);
    assert!(points(&stroke.d).iter().any(|&p| near(p, (100.0, 100.0), 0.05)), "passes through the rightmost point: {}", stroke.d);
}

#[test]
fn corpus_swoosh_fills_its_stored_geo_box() {
    check(&[(ADJ1, 17_692_637), (ADJ2, 5_952_492)], (21912.0, 43200.0), (312.07, 21600.0), (300.09, 0.0), (0.0, 43197.8), 1.0, false);
}

#[test]
fn bottom_right_quarter() {
    check(&[(ADJ1, deg(0.0)), (ADJ2, deg(90.0))], (100.0, 100.0), (0.0, 0.0), (100.0, 0.0), (0.0, 100.0), 0.05, true);
}

#[test]
fn top_half_ellipse() {
    check(&[(ADJ1, deg(180.0)), (ADJ2, deg(0.0))], (200.0, 100.0), (100.0, 100.0), (0.0, 100.0), (200.0, 100.0), 0.05, true);
}

#[test]
fn bottom_left_quarter() {
    check(&[(ADJ1, deg(90.0)), (ADJ2, deg(180.0))], (100.0, 100.0), (100.0, 0.0), (100.0, 100.0), (0.0, 0.0), 0.05, true);
}

#[test]
fn degenerate_sizes_never_panic() {
    for (w, h) in [(0.0, 0.0), (f64::NAN, 1.0), (f64::INFINITY, -3.0)] {
        assert!(matches!(geometry_in(19, &props(&[(ADJ1, deg(10.0)), (ADJ2, deg(10.0))]), w, h), Geom::Custom { .. }));
    }
}

#[test]
fn an_imported_arc_with_angles_is_custom_geometry() {
    let opt = fopt(&[(ADJ1, deg(270.0)), (ADJ2, deg(90.0))]);
    let shape = container(rt::SP_CONTAINER, 0, &[fsp(19, 2050, 0xA00), opt, anchor(800, 800, 4000, 2400)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[shape])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    let p = crate::import(&bytes).unwrap();
    let geoms: Vec<_> = p.slides[0].shapes.iter().map(|s| &s.geom).collect();
    assert!(geoms.iter().any(|g| matches!(g, Geom::Custom { .. })), "the arc imports as custom geometry: {geoms:?}");
    assert!(!geoms.iter().any(|g| matches!(g, Geom::Preset { name, .. } if name == "arc")), "not the arc preset: {geoms:?}");
}
