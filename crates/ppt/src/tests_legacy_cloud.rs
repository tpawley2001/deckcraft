//! .ppt shape type 100 is drawn by PowerPoint as a cloud, not a circular arrow; type 99 stays a
//! circular arrow.
#![allow(clippy::unwrap_used)]

use crate::draw::Props;
use crate::geom::geometry_in;
use deckcraft_model::Geom;

fn preset(shape_type: u16) -> String {
    match geometry_in(shape_type, &Props::default(), 200.0, 80.0) {
        Geom::Preset { name, .. } => name,
        g => panic!("type {shape_type}: not a preset: {g:?}"),
    }
}

#[test]
fn legacy_type_100_draws_as_a_cloud() {
    assert_eq!(preset(100), "cloud");
}

#[test]
fn legacy_type_99_stays_a_circular_arrow() {
    assert_eq!(preset(99), "circularArrow");
}
