//! .ppt arrow callouts (msosptLeftArrowCallout 77, RightArrowCallout 78, UpArrowCallout 79,
//! DownArrowCallout 80): their OfficeArt adjust values (21600-space coordinates) and OfficeArt's own
//! defaults are mapped to the DrawingML presets' adj values, so the box, shaft and head land where
//! PowerPoint draws them. Probes sit 2 pt inside / outside each edge.
//!
//! Down and up defaults: measured in PowerPoint's PDF of a real deck (492 x 204 pt down-arrow callout:
//! box bottom 136, shaft 184.5..307.5, head 123..369, head base 170; 357 x 66 pt up-arrow callout: box
//! top 22, shaft 133.875..223.125, head 89.25..267.75, head base 11). Explicit values and left/right:
//! the same semantics (left/right turned 90 degrees, "unverified: most likely").

use crate::draw::Props;
use crate::geom::geometry_in;
use crate::record::Rec;
use crate::record::build::atom;
use deckcraft_geom::KurboShape;
use deckcraft_model::Geom;

const ADJ1: u16 = 0x0147;
const ADJ2: u16 = 0x0148;
const ADJ3: u16 = 0x0149;
const ADJ4: u16 = 0x014A;

fn table(entries: &[(u16, i32)]) -> Vec<u8> {
    let mut b = vec![];
    for (id, v) in entries {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&v.to_le_bytes());
    }
    atom(crate::doc::rt::FOPT, entries.len() as u16, &b)
}

fn imported(shape_type: u16, entries: &[(u16, i32)], w: f64, h: f64) -> (String, Vec<f64>) {
    let rec = table(entries);
    let mut p = Props::default();
    p.add_table(&Rec::at(&rec, 0).unwrap());
    match geometry_in(shape_type, &p, w, h) {
        Geom::Preset { name, adj } => (name, adj),
        g => panic!("type {shape_type}: not a preset: {g:?}"),
    }
}

/// Checks each `(x, y, inside)` probe against the imported shape's outline at `w` x `h`.
fn probe(shape_type: u16, entries: &[(u16, i32)], w: f64, h: f64, name: &str, probes: &[(f64, f64, bool)]) {
    let (got, adj) = imported(shape_type, entries, w, h);
    assert_eq!(got, name);
    let g = deckcraft_geom::preset::build(&got, w, h, &adj).unwrap();
    let mut bad = vec![];
    for &(x, y, inside) in probes {
        let p = deckcraft_geom::Point::new(x, y);
        let is_in = g.paths.iter().any(|s| s.path.winding(p) != 0);
        if is_in != inside {
            bad.push((x, y, inside));
        }
    }
    assert!(bad.is_empty(), "type {shape_type} {w}x{h} adj {adj:?}: wrong probes (x, y, expected inside) {bad:?}");
}

#[test]
fn down_arrow_callout_defaults_match_powerpoint() {
    probe(
        80,
        &[],
        492.0,
        204.0,
        "downArrowCallout",
        &[
            (10.0, 134.0, true), // box bottom 136
            (10.0, 138.0, false),
            (246.0, 150.0, true), // shaft 184.5..307.5
            (186.5, 150.0, true),
            (182.5, 150.0, false),
            (305.5, 150.0, true),
            (309.5, 150.0, false),
            (128.0, 168.0, false), // beside the shaft, above the head base (170)
            (133.0, 172.0, true),  // head 123..369 at its base
            (120.0, 172.0, false),
            (359.0, 172.0, true),
            (372.0, 172.0, false),
            (246.0, 202.0, true), // tip at (246, 204)
            (236.0, 202.0, false),
        ],
    );
}

#[test]
fn up_arrow_callout_defaults_match_powerpoint() {
    probe(
        79,
        &[],
        357.0,
        66.0,
        "upArrowCallout",
        &[
            (10.0, 24.0, true), // box top 22
            (10.0, 20.0, false),
            (135.9, 16.0, true), // shaft 133.875..223.125
            (131.9, 16.0, false),
            (221.1, 16.0, true),
            (225.1, 16.0, false),
            (110.0, 9.0, true), // head 89.25..267.75 at its base (y 11), tip (178.5, 0)
            (100.0, 9.0, false),
            (247.0, 9.0, true),
            (257.0, 9.0, false),
        ],
    );
}

#[test]
fn down_arrow_callout_takes_the_files_values() {
    // adj 15455, 5174, 18593, 8849 at 300 x 200: box bottom 143.10, head 71.86..228.14 with its base
    // at 172.16, shaft 122.90..177.10.
    let vals = [(ADJ1, 15455), (ADJ2, 5174), (ADJ3, 18593), (ADJ4, 8849)];
    probe(
        80,
        &vals,
        300.0,
        200.0,
        "downArrowCallout",
        &[
            (5.0, 141.1, true),
            (5.0, 145.1, false),
            (124.9, 158.0, true),
            (120.9, 158.0, false),
            (175.1, 158.0, true),
            (179.1, 158.0, false),
            (80.0, 170.0, false),
            (80.0, 174.16, true),
            (74.0, 174.16, false),
        ],
    );
}

#[test]
fn right_and_left_arrow_callouts_are_the_turned_layout() {
    // Right, defaults at 300 x 120: box right 200, shaft 45..75, head 30..90 based at x 250, tip x 300.
    probe(
        78,
        &[],
        300.0,
        120.0,
        "rightArrowCallout",
        &[
            (198.0, 5.0, true),
            (202.0, 5.0, false),
            (225.0, 47.0, true),
            (225.0, 43.0, false),
            (225.0, 73.0, true),
            (225.0, 77.0, false),
            (248.0, 35.0, false),
            (252.0, 35.0, true),
            (252.0, 28.0, false),
        ],
    );
    // Left, defaults at 300 x 120: box left 100, head based at x 50, tip x 0.
    probe(
        77,
        &[],
        300.0,
        120.0,
        "leftArrowCallout",
        &[
            (102.0, 5.0, true),
            (98.0, 5.0, false),
            (75.0, 47.0, true),
            (75.0, 43.0, false),
            (52.0, 35.0, false),
            (48.0, 35.0, true),
            (48.0, 28.0, false),
        ],
    );
}

#[test]
fn hostile_values_stay_finite() {
    for t in 77..=80u16 {
        for vals in [
            vec![(ADJ1, i32::MIN), (ADJ2, i32::MAX), (ADJ3, i32::MIN), (ADJ4, i32::MAX)],
            vec![(ADJ1, 30000), (ADJ2, -5000), (ADJ3, 0), (ADJ4, 21600)],
        ] {
            for (w, h) in [(100.0, 100.0), (0.0, f64::NAN), (500.0, 10.0)] {
                let (_, a) = imported(t, &vals, w, h);
                assert!(a.iter().all(|v| v.is_finite()), "type {t} {w}x{h}: {a:?}");
            }
        }
    }
}
