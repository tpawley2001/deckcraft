//! Custom geometry guide formulas (ECMA-376 Part 1 §20.1.9.11) evaluated the way PowerPoint does:
//! `sqrt` takes the root of the absolute value, `at2 x y` is atan2(y, x) in 60000ths of a degree
//! (0 for 0, 0), and `mod` is the length of a 3-vector.

use crate::custgeom::Guides;

#[test]
fn guide_formulas_follow_powerpoint() {
    let g = Guides::new(1000.0, 500.0);
    for (fmla, want) in [
        ("sqrt -16", 4.0),
        ("sqrt 16", 4.0),
        ("mod 3 4 12", 13.0),
        ("at2 0 0", 0.0),
        ("at2 1 1", 2_700_000.0),
        ("at2 -1 0", 10_800_000.0),
        ("sin 100 5400000", 100.0),
        ("cos 100 10800000", -100.0),
    ] {
        let got = g.eval(fmla);
        assert!((got - want).abs() < 1e-6, "{fmla}: got {got}, want {want}");
    }
}
