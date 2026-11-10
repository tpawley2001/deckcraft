//! The remaining action-button icons (Information, Beginning, End, Return, Document, Sound, Movie) at
//! the size, orientation and shading PowerPoint draws them. Bounds were measured from PowerPoint's PDF
//! export of 90 x 84 pt outlined buttons, in units of the shorter side `ss` from the button centre;
//! shading follows the ECMA-376 preset shape definitions.

use super::*;
use kurbo::{PathEl, Shape};

const SIZES: [(f64, f64); 3] = [(100.0, 100.0), (200.0, 100.0), (80.0, 160.0)];

fn geo(name: &str, w: f64, h: f64) -> Geometry {
    build(name, w, h, &[]).unwrap_or_else(|| panic!("{name} did not build"))
}

fn is_icon(m: FillMode) -> bool {
    matches!(m, FillMode::Darken | FillMode::DarkenLess | FillMode::Lighten | FillMode::LightenLess)
}

fn modes(g: &Geometry) -> Vec<FillMode> {
    g.paths.iter().map(|s| s.fill).filter(|m| is_icon(*m)).collect()
}

fn icon(g: &Geometry) -> Rect {
    g.paths.iter().filter(|s| is_icon(s.fill)).map(|s| s.path.bounding_box()).reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO)
}

fn vertices(g: &Geometry) -> Vec<(f64, f64)> {
    let mut v = Vec::new();
    for s in g.paths.iter().filter(|s| is_icon(s.fill)) {
        for el in s.path.elements() {
            match *el {
                PathEl::MoveTo(p) | PathEl::LineTo(p) | PathEl::QuadTo(_, p) | PathEl::CurveTo(_, _, p) => v.push((p.x, p.y)),
                PathEl::ClosePath => {}
            }
        }
    }
    v
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

/// (preset, x half-extent, y top, y bottom) in units of ss from the centre.
const BOUNDS: [(&str, f64, f64, f64); 7] = [
    ("actionButtonInformation", 0.375, -0.375, 0.375),
    ("actionButtonBeginning", 0.375, -0.375, 0.375),
    ("actionButtonEnd", 0.375, -0.375, 0.375),
    ("actionButtonReturn", 0.375, -0.375, 0.375),
    ("actionButtonDocument", 0.28125, -0.375, 0.375),
    ("actionButtonSound", 0.375, -0.375, 0.375),
    ("actionButtonMovie", 0.375, -0.19, 0.164),
];

#[test]
fn icons_have_powerpoints_bounds() {
    let mut bad = Vec::new();
    for (name, hx, y0, y1) in BOUNDS {
        for (w, h) in SIZES {
            let ss = w.min(h);
            let (cx, cy) = (w / 2.0, h / 2.0);
            let b = icon(&geo(name, w, h));
            let tol = ss * 0.02;
            let want = Rect::new(cx - hx * ss, cy + y0 * ss, cx + hx * ss, cy + y1 * ss);
            if !(close(b.x0, want.x0, tol) && close(b.x1, want.x1, tol) && close(b.y0, want.y0, tol) && close(b.y1, want.y1, tol)) {
                bad.push(format!("{name} {w}x{h}: icon {b:?}, want {want:?}"));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn return_arrow_points_up_at_the_upper_right() {
    for (w, h) in SIZES {
        let ss = w.min(h);
        let (cx, cy) = (w / 2.0, h / 2.0);
        let g = geo("actionButtonReturn", w, h);
        let v = vertices(&g);
        let top = v.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
        assert!(close(top, cy - 0.375 * ss, ss * 0.02), "{w}x{h}: top {top}");
        // The arrow tip is the single topmost vertex, right of centre.
        let tips: Vec<_> = v.iter().filter(|p| close(p.1, top, ss * 0.005)).collect();
        assert!(!tips.is_empty());
        for p in &tips {
            assert!(close(p.0, cx + 0.186 * ss, ss * 0.03), "{w}x{h}: tip at x {} want {}", p.0, cx + 0.186 * ss);
        }
    }
}

#[test]
fn beginning_bar_is_left_and_end_bar_is_right() {
    // Bar and triangle both span the icon's full height; the triangle's tip (a vertex at mid height
    // inside the icon) points towards the bar.
    for (name, right) in [("actionButtonBeginning", false), ("actionButtonEnd", true)] {
        for (w, h) in SIZES {
            let ss = w.min(h);
            let (cx, cy) = (w / 2.0, h / 2.0);
            let g = geo(name, w, h);
            let b = icon(&g);
            let v = vertices(&g);
            let tips: Vec<f64> =
                v.iter().filter(|p| close(p.1, cy, ss * 0.01) && p.0 > b.x0 + 0.05 * ss && p.0 < b.x1 - 0.05 * ss).map(|p| p.0).collect();
            assert!(!tips.is_empty(), "{name} {w}x{h}: no triangle tip at mid height in {v:?}");
            for x in &tips {
                assert!(
                    if right { *x > cx } else { *x < cx },
                    "{name} {w}x{h}: tip at x {x}, bar should be on the {}",
                    if right { "right" } else { "left" }
                );
            }
            // The bar's outer edge spans the full icon height.
            let edge = if right { b.x1 } else { b.x0 };
            let ys: Vec<f64> = v.iter().filter(|p| close(p.0, edge, ss * 0.005)).map(|p| p.1).collect();
            assert!(
                ys.iter().any(|y| close(*y, b.y0, ss * 0.01)) && ys.iter().any(|y| close(*y, b.y1, ss * 0.01)),
                "{name} {w}x{h}: no full-height bar at x {edge}: {ys:?}"
            );
        }
    }
}

#[test]
fn information_has_a_lighter_i_inside_its_circle() {
    for (w, h) in SIZES {
        let ss = w.min(h);
        let cx = w / 2.0;
        let g = geo("actionButtonInformation", w, h);
        let circle = g.paths.iter().filter(|s| s.fill == FillMode::Darken).map(|s| s.path.bounding_box()).reduce(|a, b| a.union(b));
        let i = g.paths.iter().filter(|s| s.fill == FillMode::Lighten).map(|s| s.path.bounding_box()).reduce(|a, b| a.union(b));
        let (Some(circle), Some(i)) = (circle, i) else { panic!("{w}x{h}: want a Darken circle and a Lighten i, got {:?}", modes(&g)) };
        assert!(circle.contains(i.origin()) && circle.contains(Point::new(i.x1, i.y1)), "{w}x{h}: i {i:?} outside circle {circle:?}");
        assert!(close(i.center().x, cx, ss * 0.03), "{w}x{h}: i not centred {i:?}");
        assert!(i.height() >= 0.35 * ss && i.width() <= 0.25 * ss, "{w}x{h}: i {i:?} is not a tall narrow mark");
    }
}

#[test]
fn icon_shading_follows_the_preset_definitions() {
    let has = |g: &Geometry, m: FillMode| g.paths.iter().any(|s| s.fill == m);
    for name in ["actionButtonBeginning", "actionButtonEnd", "actionButtonReturn", "actionButtonSound", "actionButtonMovie"] {
        let g = geo(name, 100.0, 100.0);
        assert!(has(&g, FillMode::Darken) && !has(&g, FillMode::DarkenLess), "{name}: {:?}", modes(&g));
    }
    let doc = geo("actionButtonDocument", 100.0, 100.0);
    assert!(has(&doc, FillMode::DarkenLess) && has(&doc, FillMode::Darken), "document page DarkenLess + corner Darken: {:?}", modes(&doc));
}
