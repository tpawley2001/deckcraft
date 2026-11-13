//! Legacy circular arrows (OfficeArt shape type 99) keep their angles (adjustValue = tail, adjust2Value =
//! head base, screen degrees) and ring thickness (adjust3Value / 21600 of the radius), as PowerPoint draws them.
//! Measured points: see the task spec table (box 159.125 pt square, tail -110, head base -85, adjust3 7200).
//!
//! TODO(worker): replace this stub with the tests from the spec.
#![allow(clippy::unwrap_used)]

#[test]
#[ignore = "stub: the worker replaces it with the real tests from the spec"]
fn circular_arrow_keeps_its_angles_and_thickness() {}
