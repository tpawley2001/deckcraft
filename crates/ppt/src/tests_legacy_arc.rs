//! Legacy .ppt arcs (OfficeArt shape type 19, `msosptArc`): with the default angles the anchor is the
//! quarter of the ellipse itself, so the arc runs from the top-left corner to the bottom-right corner on an
//! ellipse centred at the bottom-left corner. Expected points measured from PowerPoint's PDF of a corpus
//! deck (anchor 662.25 x 539 pt: arc through (468.28, 157.9) = (0.7071 w, 0.2929 h)).

use crate::draw::Props;
use crate::geom::geometry_in;
use crate::record::Rec;
use crate::record::build::atom;
use deckcraft_model::{CustomPath, Geom};

fn props(entries: &[(u16, i32)]) -> Props<'static> {
    let mut b = vec![];
    for (id, v) in entries {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&v.to_le_bytes());
    }
    let rec: &'static [u8] = Box::leak(atom(crate::doc::rt::FOPT, entries.len() as u16, &b).into_boxed_slice());
    let mut p = Props::default();
    p.add_table(&Rec::at(rec, 0).unwrap());
    p
}

/// Points sampled along a path's `d` (M/L/C/Q/Z), normalised by its own (w, h).
fn samples(p: &CustomPath) -> (Vec<(f64, f64)>, (f64, f64), (f64, f64)) {
    let toks: Vec<&str> = p.d.split(|c: char| c.is_whitespace() || c == ',').filter(|t| !t.is_empty()).collect();
    let mut i = 0;
    let num = |i: &mut usize| -> f64 {
        let v: f64 = toks[*i].parse().unwrap_or_else(|_| panic!("bad number {:?} in {:?}", toks[*i], p.d));
        *i += 1;
        v
    };
    let (mut cur, mut first, mut pts) = ((0.0, 0.0), None, vec![]);
    while i < toks.len() {
        let cmd = toks[i];
        i += 1;
        match cmd {
            "M" | "L" => {
                cur = (num(&mut i), num(&mut i));
                first.get_or_insert(cur);
                pts.push(cur);
            }
            "C" | "Q" => {
                let n = if cmd == "C" { 3 } else { 2 };
                let mut c = vec![cur];
                for _ in 0..n {
                    c.push((num(&mut i), num(&mut i)));
                }
                for s in 1..=32 {
                    let t = f64::from(s) / 32.0;
                    let mut q = c.clone();
                    while q.len() > 1 {
                        q = q.windows(2).map(|w| (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t)).collect();
                    }
                    pts.push(q[0]);
                }
                cur = *c.last().unwrap();
            }
            "Z" | "z" => {}
            other => panic!("unexpected path command {other:?} in {:?}", p.d),
        }
    }
    let n = |(x, y): (f64, f64)| (x / p.w, y / p.h);
    (pts.into_iter().map(n).collect(), n(first.expect("empty path")), n(cur))
}

fn arc_paths(w: f64, h: f64) -> Vec<CustomPath> {
    match geometry_in(19, &props(&[]), w, h) {
        Geom::Custom { paths, .. } => paths,
        g => panic!("a default .ppt arc should be custom geometry spanning its box, got {g:?}"),
    }
}

fn near(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() < 0.005 && (a.1 - b.1).abs() < 0.005
}

#[test]
fn default_arc_runs_corner_to_corner() {
    let paths = arc_paths(662.25, 539.0);
    let stroked: Vec<_> = paths.iter().filter(|p| p.stroke).collect();
    assert_eq!(stroked.len(), 1, "one stroked sub-path: {paths:?}");
    let (pts, start, end) = samples(stroked[0]);
    assert!(near(start, (0.0, 0.0)), "starts at the top-left corner: {start:?}");
    assert!(near(end, (1.0, 1.0)), "ends at the bottom-right corner: {end:?}");
    // PowerPoint's arc passes through (468.28, 157.9) of 662.25 x 539.
    assert!(pts.iter().any(|&p| near(p, (468.28 / 662.25, 157.9 / 539.0))), "misses PowerPoint's 45-degree point: {pts:?}");
    // Every point lies on the ellipse centred at the bottom-left corner with radii (w, h).
    for &(x, y) in &pts {
        let r = x * x + (1.0 - y) * (1.0 - y);
        assert!((r - 1.0).abs() < 0.01, "({x:.4}, {y:.4}) is off the ellipse (r^2 = {r:.4})");
    }
}

#[test]
fn default_arc_stroke_is_open_and_fill_is_the_wedge() {
    let paths = arc_paths(300.0, 100.0);
    for p in paths.iter().filter(|p| p.stroke) {
        assert_eq!(p.fill, deckcraft_geom::preset::FillMode::None, "the stroked arc is not filled: {p:?}");
        assert!(!p.d.contains('Z') && !p.d.contains('z'), "the stroked arc is open: {:?}", p.d);
    }
    let filled: Vec<_> = paths.iter().filter(|p| p.fill != deckcraft_geom::preset::FillMode::None).collect();
    assert_eq!(filled.len(), 1, "one fill sub-path (the pie wedge): {paths:?}");
    assert!(!filled[0].stroke, "the wedge is not stroked: {:?}", filled[0]);
    let (pts, _, _) = samples(filled[0]);
    assert!(pts.iter().any(|&p| near(p, (0.0, 1.0))), "the wedge reaches the centre (bottom-left corner): {:?}", filled[0].d);
}

#[test]
fn arc_with_adjust_values_is_custom_geometry() {
    // Non-default angles draw the stored arc in its own box (tests_legacy_arc_angles.rs), not the preset.
    match geometry_in(19, &props(&[(0x0147, -90 << 16), (0x0148, 90 << 16)]), 200.0, 100.0) {
        Geom::Custom { .. } => {}
        g => panic!("expected custom geometry, got {g:?}"),
    }
}
