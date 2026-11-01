//! 3-D column and bar charts (`c:bar3DChart`) draw as a 3-D scene: walls, floor, depth rows and
//! box faces, as PowerPoint draws them. See the task spec for the table of cases.

/// PowerPoint's view when `c:view3D` gives no rotation: (rotX, rotY) in degrees.
pub const DEFAULT_ROTATION: (f64, f64) = (15.0, 20.0);

#[test]
fn default_rotation_is_powerpoints() {
    // Worker: replace with the import, round-trip and render assertions from the spec.
    assert_eq!(DEFAULT_ROTATION, (15.0, 20.0));
}
