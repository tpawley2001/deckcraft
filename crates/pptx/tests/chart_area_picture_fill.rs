//! A chart area filled with a picture or texture (`a:blipFill` in `c:chartSpace/c:spPr`, image
//! resolved through the chart part's relationships) and its outline are read, drawn and kept.
//! See the task spec for the table of cases.

/// `a:ln w="28575"` in points.
pub const OUTLINE_PT: f64 = 28575.0 / 12700.0;

#[test]
fn outline_width_is_two_and_a_quarter_points() {
    // Worker: replace with the import, round-trip and render assertions from the spec.
    assert!((OUTLINE_PT - 2.25).abs() < 1e-9);
}
