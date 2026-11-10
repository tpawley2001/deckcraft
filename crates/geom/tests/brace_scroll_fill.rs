//! `bracePair`, `verticalScroll` and `horizontalScroll` at their default adjust values fill the area
//! PowerPoint fills. Points are given for a 300x300 box and checked scaled at 72, 144 and 300; they
//! were measured from PowerPoint's PDF export of 72 pt shapes (288 dpi, scaled to 300 units).
//! Inside points lie at least 4 px inside PowerPoint's ink, outside points at least 5 px from any ink.

use deckcraft_geom::preset::{FillMode, Geometry, build};
use deckcraft_geom::{KurboShape, Point};

const SIZES: [f64; 3] = [72.0, 144.0, 300.0];

fn filled(g: &Geometry, p: Point) -> bool {
    g.paths.iter().filter(|s| s.fill != FillMode::None).any(|s| s.path.contains(p))
}

fn check(name: &str, inside: &[(f64, f64)], outside: &[(f64, f64)]) {
    for sz in SIZES {
        let g = build(name, sz, sz, &[]).unwrap_or_else(|| panic!("{name} builds at {sz}"));
        let k = sz / 300.0;
        for &(x, y) in inside {
            assert!(filled(&g, Point::new(x * k, y * k)), "{name} at {sz}: PowerPoint fills ({x}, {y}) (of 300), we leave it empty");
        }
        for &(x, y) in outside {
            assert!(!filled(&g, Point::new(x * k, y * k)), "{name} at {sz}: PowerPoint leaves ({x}, {y}) (of 300) empty, we fill it");
        }
    }
}

#[test]
fn brace_pair_fills_only_between_its_braces() {
    check(
        "bracePair",
        &[(31.2, 62.5), (37.5, 225.0), (264.6, 62.5), (264.6, 225.0), (18.8, 150.0), (283.3, 150.0)],
        &[(12.5, 62.5), (12.5, 225.0), (289.6, 100.0), (283.3, 212.5), (6.2, 25.0), (289.6, 275.0)],
    );
}

#[test]
fn vertical_scroll_body_is_as_narrow_as_powerpoints() {
    check(
        "verticalScroll",
        &[(258.3, 62.5), (258.3, 150.0), (258.3, 237.5), (6.2, 275.0), (37.5, 275.0), (270.8, 25.0), (289.6, 25.0)],
        &[(12.5, 62.5), (25.0, 150.0), (12.5, 225.0), (283.3, 100.0), (277.1, 175.0), (289.6, 262.5)],
    );
}

#[test]
fn horizontal_scroll_leaves_powerpoints_corners_empty() {
    check(
        "horizontalScroll",
        &[(6.2, 150.0), (289.6, 150.0), (6.2, 50.0), (289.6, 250.0), (270.8, 25.0), (12.5, 275.0)],
        &[(12.5, 25.0), (31.2, 25.0), (264.6, 275.0), (289.6, 275.0)],
    );
}
