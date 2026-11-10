//! Picture bullets (`Bullet::Picture`, DrawingML `a:buBlip`) are laid out and drawn. Expected
//! geometry measured from PowerPoint's PDF of a real deck: 28 pt Times New Roman, buSzPct 100%,
//! marL 27 pt, indent -27 pt -> the picture is 19.25 pt square, its left edge at marL + indent,
//! its bottom about 1.5 pt below the first baseline; the text still starts at marL.
//! The worker fills in the assertions listed in the task spec (P02-386).
#![allow(clippy::unwrap_used)]

/// Measured picture height for a 28 pt bullet, in points.
pub(crate) const PICTURE_HEIGHT_28PT: f64 = 19.25;
/// Measured offset of the picture's bottom below the baseline for a 28 pt bullet, in points.
pub(crate) const PICTURE_BOTTOM_BELOW_BASELINE_28PT: f64 = 1.5;

#[test]
fn measured_ratio_is_about_069() {
    assert!((PICTURE_HEIGHT_28PT / 28.0 - 0.6875).abs() < 1e-9);
    assert!(PICTURE_BOTTOM_BELOW_BASELINE_28PT > 0.0);
}
