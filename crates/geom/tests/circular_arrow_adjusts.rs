//! Circular arrows with an author's adjust values, as PowerPoint draws them. Points are given for a
//! 300x300 box and checked at 72, 144 and 300 (scaled): the corpus shapes are 72 pt, and the
//! geometry must not change with the size. Inside/outside points and ink fractions were measured from PowerPoint's PDF export of 72 pt
//! shapes (rendered at 288 dpi, scaled to 300 units). Inside points lie at least 5 px (at 288 dpi)
//! inside PowerPoint's ink, outside points at least 12 px away from any ink (the 1 pt outline
//! included), so they don't depend on anti-aliasing or the outline width.
//!
//! Adjusts (ECMA-376 Part 1 Annex D): adj1 band thickness, adj2 arrowhead angle, adj3 end angle,
//! adj4 start angle, adj5 arrowhead half-width.

use deckcraft_geom::KurboShape;
use deckcraft_geom::Point;
use deckcraft_geom::preset::{FillMode, Geometry, build};

/// Box sizes checked; points and samples are scaled from 300.
const SIZES: [f64; 3] = [72.0, 144.0, 300.0];

fn geom(name: &str, sz: f64, adj: &[f64]) -> Geometry {
    build(name, sz, sz, adj).unwrap_or_else(|| panic!("{name} builds at {sz}"))
}

fn filled(g: &Geometry, p: Point) -> bool {
    g.paths.iter().filter(|s| s.fill != FillMode::None).any(|s| s.path.contains(p))
}

/// Share of the `sz` x `sz` box the filled sub-paths cover, sampled on a 100x100 grid.
fn ink_fraction(g: &Geometry, sz: f64) -> f64 {
    let mut n = 0usize;
    let mut total = 0usize;
    for j in 0..100 {
        for i in 0..100 {
            total += 1;
            if filled(g, Point::new((0.5 + f64::from(i)) * sz / 100.0, (0.5 + f64::from(j)) * sz / 100.0)) {
                n += 1;
            }
        }
    }
    n as f64 / total as f64
}

/// Checks the points at every size in `SIZES`; returns the geometry at each size.
fn check(name: &str, adj: &[f64], inside: &[(f64, f64)], outside: &[(f64, f64)]) -> Vec<(f64, Geometry)> {
    SIZES
        .iter()
        .map(|&sz| {
            let g = geom(name, sz, adj);
            let k = sz / 300.0;
            for &(x, y) in inside {
                assert!(filled(&g, Point::new(x * k, y * k)), "{name} {adj:?} at {sz}: PowerPoint paints ({x}, {y}) (of 300), we leave it empty");
            }
            for &(x, y) in outside {
                assert!(!filled(&g, Point::new(x * k, y * k)), "{name} {adj:?} at {sz}: PowerPoint leaves ({x}, {y}) (of 300) empty, we paint it");
            }
            (sz, g)
        })
        .collect()
}

const LR: [f64; 5] = [0.0, 3386561.0, 821062.0, 18433011.0, 4499.0];
const CA: [f64; 5] = [38688.0, 3165697.0, 18399225.0, 4721404.0, 19344.0];
const LCA: [f64; 5] = [4131.0, -1142319.0, 19120664.0, 7832775.0, 20064.0];

#[test]
fn zero_thickness_left_right_circular_arrow_is_a_thin_arc() {
    // PowerPoint: 6.8% of the box inked (outline included); centre and left half empty.
    let all = check(
        "leftRightCircularArrow",
        &LR,
        &[(187.5, 37.5), (212.5, 37.5)],
        &[
            (150.0, 150.0),
            (37.5, 37.5),
            (37.5, 150.0),
            (37.5, 262.5),
            (87.5, 87.5),
            (87.5, 212.5),
            (112.5, 137.5),
            (162.5, 162.5),
            (187.5, 187.5),
            (212.5, 112.5),
            (237.5, 137.5),
            (137.5, 237.5),
            (262.5, 12.5),
            (12.5, 262.5),
        ],
    );
    for (sz, g) in &all {
        let f = ink_fraction(g, *sz);
        assert!(f < 0.12, "leftRightCircularArrow {LR:?} at {sz}: fills {f:.3} of the box, PowerPoint inks 0.068");
        for s in &g.paths {
            for el in s.path.elements() {
                if let Some(p) = el.end_point() {
                    assert!(p.x.is_finite() && p.y.is_finite(), "non-finite point {p:?} at {sz}");
                }
            }
        }
    }
}

#[test]
fn thick_circular_arrow_leaves_powerpoints_open_wedge() {
    check(
        "circularArrow",
        &CA,
        &[
            (112.5, 12.5),
            (187.5, 12.5),
            (62.5, 37.5),
            (237.5, 37.5),
            (237.5, 62.5),
            (12.5, 137.5),
            (37.5, 212.5),
            (87.5, 237.5),
            (162.5, 262.5),
            (112.5, 112.5),
        ],
        &[
            (162.5, 137.5),
            (212.5, 137.5),
            (262.5, 112.5),
            (262.5, 87.5),
            (187.5, 187.5),
            (237.5, 212.5),
            (262.5, 262.5),
            (212.5, 262.5),
            (12.5, 12.5),
            (12.5, 262.5),
        ],
    );
}

#[test]
fn left_circular_arrow_still_matches() {
    // Already drawn like PowerPoint: keep it so.
    check(
        "leftCircularArrow",
        &LCA,
        &[(212.5, 87.5), (237.5, 137.5), (237.5, 162.5), (212.5, 212.5), (162.5, 237.5)],
        &[(150.0, 150.0), (37.5, 137.5), (87.5, 187.5), (262.5, 112.5), (112.5, 62.5), (262.5, 262.5)],
    );
}
