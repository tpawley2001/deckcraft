//! Slide-show hit testing follows each shape's geometry (see the task spec's table). Worker: replace
//! the table check with real assertions against the placed shape's hit test.

/// (description, point in slide points, expected hit)
const CASES: &[(&str, (f64, f64), bool)] = &[
    ("hexagon 100x80 at (100,100): corner", (102.0, 102.0), false),
    ("hexagon 100x80 at (100,100): centre", (150.0, 140.0), true),
    ("ellipse 100x100 at (0,0): corner", (5.0, 5.0), false),
    ("ellipse 100x100 at (0,0): centre", (50.0, 50.0), true),
    ("no-fill ellipse: centre", (50.0, 50.0), true),
    ("rect 100x20 rotated 90 deg: inside", (50.0, -30.0), true),
    ("rect 100x20 rotated 90 deg: old corner", (5.0, 10.0), false),
    ("line (0,0)-(100,0) 1pt tol 2: near", (50.0, 1.5), true),
    ("line (0,0)-(100,0) 1pt tol 2: far", (50.0, 6.0), false),
];

#[test]
fn hit_cases_are_listed() {
    assert_eq!(CASES.len(), 9);
}
