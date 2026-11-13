//! Legacy circular arrows (OfficeArt shape type 99) keep their angles (adjustValue = tail, adjust2Value =
//! head base, screen degrees) and ring thickness (adjust3Value / 21600 of the radius), as PowerPoint draws them.
//!
//! Measured from PowerPoint's PDF export of one shape: a 159.125 pt square box at (274.5, 120.25),
//! tail -110 deg, head base -85 deg, adjust3Value 7200. The body is the ring between R (half the box)
//! and R - t (t = R * 7200 / 21600); the head base spans the mid radius +/- 1.25 t at the head-base angle.
//! The tip rule (1.25 t past the base's middle along the clockwise tangent, which puts it at radius
//! 74.1 and -58.4 deg here) is unverified beyond one measured shape.
#![allow(clippy::unwrap_used)]

use crate::draw::{Props, prop};
use crate::geom::geometry_in;
use crate::record::Rec;
use crate::record::build::atom;
use deckcraft_model::Geom;

fn table(entries: &[(u16, u32)]) -> Vec<u8> {
    let b: Vec<u8> = entries.iter().flat_map(|(id, op)| [&id.to_le_bytes()[..], &op.to_le_bytes()].concat()).collect();
    atom(crate::doc::rt::FOPT, entries.len() as u16, &b)
}

fn load(t: &[u8]) -> Props<'_> {
    let mut p = Props::default();
    p.add_table(&Rec::at(t, 0).unwrap());
    p
}

/// The coordinate pairs of a path's commands.
fn points(d: &str) -> Vec<(f64, f64)> {
    let nums: Vec<f64> = d.split_whitespace().filter_map(|s| s.parse().ok()).collect();
    nums.chunks(2).filter(|c| c.len() == 2).map(|c| (c[0], c[1])).collect()
}

const SIDE: f64 = 159.125;

fn measured_props() -> Vec<u8> {
    table(&[(prop::ADJUST_VALUE, (-7_208_960i32) as u32), (prop::ADJUST2_VALUE, (-5_570_560i32) as u32), (prop::ADJUST3_VALUE, 7200)])
}

#[test]
fn circular_arrow_keeps_its_angles_and_thickness() {
    let t = measured_props();
    let Geom::Custom { paths, .. } = geometry_in(99, &load(&t), SIDE, SIDE) else { panic!("not custom") };
    assert_eq!(paths.len(), 1);
    let path = &paths[0];
    assert_eq!((path.w, path.h), (SIDE, SIDE));
    assert!(path.stroke && path.d.ends_with('Z'), "{}", path.d);
    let pts = points(&path.d);
    let measured = [
        ("outer ring, tail", (326.85, 125.05)),
        ("outer ring, head base", (360.99, 120.55)),
        ("inner ring, tail", (335.92, 149.97)),
        ("inner ring, head base", (358.68, 146.97)),
        ("head base, outer", (362.73, 100.74)),
        ("head base, inner", (356.95, 166.79)),
        ("head tip", (392.86, 136.65)),
    ];
    for (name, (x, y)) in measured {
        let (x, y) = (x - 274.5, y - 120.25);
        assert!(pts.iter().any(|p| (p.0 - x).hypot(p.1 - y) <= 0.5), "{name} ({x}, {y}) not in {}", path.d);
    }
}

#[test]
fn a_circular_arrow_without_adjust_values_keeps_the_preset() {
    let g = geometry_in(99, &Props::default(), SIDE, SIDE);
    assert_eq!(g, Geom::Preset { name: "circularArrow".into(), adj: vec![] });
}

#[test]
fn a_wide_circular_arrow_scales_x_and_y_separately() {
    let t = measured_props();
    let Geom::Custom { paths, .. } = geometry_in(99, &load(&t), 2.0 * SIDE, SIDE) else { panic!("not custom") };
    let pts = points(&paths[0].d);
    // The tip of the square shape, stretched to twice the width.
    assert!(pts.iter().any(|p| (p.0 - 2.0 * (392.86 - 274.5)).hypot(p.1 - (136.65 - 120.25)) <= 1.0), "{}", paths[0].d);
}

#[test]
fn one_adjust_value_alone_takes_the_defaults_for_the_others() {
    let t = table(&[(prop::ADJUST3_VALUE, 5400)]);
    let Geom::Custom { paths, .. } = geometry_in(99, &load(&t), 100.0, 100.0) else { panic!("not custom") };
    // Tail at -180 deg: the outer edge starts at the box's left middle.
    let pts = points(&paths[0].d);
    let near = |p: (f64, f64), q: (f64, f64)| (p.0 - q.0).hypot(p.1 - q.1) < 1e-6;
    assert!(near(pts[0], (12.5, 50.0)) && near(pts[1], (0.0, 50.0)), "{}", paths[0].d);
    // Head base at 0 deg, thickness 1/4 of the radius: the head base spans 87.5 +/- 15.625 at mid height.
    assert!(pts.iter().any(|&p| near(p, (109.375, 50.0))) && pts.iter().any(|&p| near(p, (78.125, 50.0))), "{}", paths[0].d);
}
