//! Action-button icons at the size and shading PowerPoint draws them (measured from its PDF export
//! of 23.75 pt buttons filled #C0C0C0: icons span 3/4 of the shorter side; forward, back, the
//! house's roof and the help mark are shaded darker than the house's walls).

use super::*;
use kurbo::Shape;

const SIZES: [(f64, f64); 3] = [(100.0, 100.0), (200.0, 100.0), (80.0, 160.0)];

fn shaded(g: &Geometry, mode: FillMode) -> Vec<Rect> {
    g.paths.iter().filter(|s| s.fill == mode).map(|s| s.path.bounding_box()).collect()
}

fn union(r: &[Rect]) -> Rect {
    r.iter().copied().reduce(|a, b| a.union(b)).unwrap_or(Rect::ZERO)
}

fn icon(name: &str, w: f64, h: f64) -> Rect {
    let g = build(name, w, h, &[]).unwrap_or_else(|| panic!("{name} did not build"));
    let mut all = shaded(&g, FillMode::Darken);
    all.extend(shaded(&g, FillMode::DarkenLess));
    union(&all)
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn forward_back_home_icons_span_three_quarters_of_the_short_side() {
    for name in ["actionButtonForwardNext", "actionButtonBackPrevious", "actionButtonHome"] {
        for (w, h) in SIZES {
            let ss = w.min(h);
            let (cx, cy, d) = (w / 2.0, h / 2.0, ss * 3.0 / 8.0);
            let b = icon(name, w, h);
            let tol = ss * 0.02;
            assert!(
                close(b.x0, cx - d, tol) && close(b.x1, cx + d, tol) && close(b.y0, cy - d, tol) && close(b.y1, cy + d, tol),
                "{name} {w}x{h}: icon {b:?}, want x {}..{} y {}..{}",
                cx - d,
                cx + d,
                cy - d,
                cy + d
            );
        }
    }
}

#[test]
fn forward_back_and_help_icons_are_darkened() {
    for name in ["actionButtonForwardNext", "actionButtonBackPrevious", "actionButtonHelp"] {
        let g = build(name, 100.0, 100.0, &[]).unwrap_or_else(|| panic!("{name}"));
        assert!(!shaded(&g, FillMode::Darken).is_empty(), "{name}: no Darken icon path");
        assert!(shaded(&g, FillMode::DarkenLess).is_empty(), "{name}: icon should not be DarkenLess");
    }
}

#[test]
fn home_roof_is_darker_than_its_walls() {
    let g = build("actionButtonHome", 100.0, 100.0, &[]).unwrap_or_else(|| panic!("home"));
    let dark = union(&shaded(&g, FillMode::Darken));
    let less = union(&shaded(&g, FillMode::DarkenLess));
    assert!(dark.area() > 0.0 && less.area() > 0.0, "roof {dark:?} walls {less:?}");
    // The roof is the top of the house: it starts at the icon's top edge, above the walls.
    assert!(close(dark.y0, 50.0 - 37.5, 2.0), "roof top {dark:?}");
    assert!(less.y1 > dark.y1 && close(less.y1, 50.0 + 37.5, 2.0), "walls {less:?} below roof {dark:?}");
}

#[test]
fn help_is_a_question_mark_not_a_circle() {
    for (w, h) in SIZES {
        let ss = w.min(h);
        let (cx, cy) = (w / 2.0, h / 2.0);
        let g = build("actionButtonHelp", w, h, &[]).unwrap_or_else(|| panic!("help"));
        let parts = shaded(&g, FillMode::Darken);
        let b = union(&parts);
        assert!(close(b.height(), ss * 0.75, ss * 0.03), "{w}x{h}: help height {b:?}");
        assert!(b.width() >= ss * 0.40 && b.width() <= ss * 0.48, "{w}x{h}: help width {} want 0.40-0.48 ss", b.width());
        assert!(close(b.center().x, cx, ss * 0.03) && close(b.center().y, cy, ss * 0.03), "{w}x{h}: off centre {b:?}");
        // The dot is its own closed sub-path at the bottom, separate from the hook.
        let subpaths: usize = g
            .paths
            .iter()
            .filter(|s| s.fill == FillMode::Darken)
            .map(|s| s.path.elements().iter().filter(|e| matches!(e, kurbo::PathEl::MoveTo(_))).count())
            .sum();
        assert!(subpaths >= 2, "{w}x{h}: help needs a hook and a dot, got {subpaths} sub-path(s)");
    }
}
