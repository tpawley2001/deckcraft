//! Front face of a legacy 3-D shape (PowerPoint 97-2003 extrusion, imported as a `legacyOblique…`
//! camera with the `legacyFlat3` light rig, ECMA-376 Part 1 20.1.5.10 / 20.1.10.30 / 20.1.10.47).
//! PowerPoint lights the front face: a solid face draws at about 0.75 × its fill colour per channel
//! (measured on PowerPoint's PDF export of four legacy decks, three cameras: 99CCFF -> 7299BF,
//! FF9999 -> C17474, FFFFFF -> C1C1C1, FFF4C5 -> BFB794).
#![allow(clippy::unwrap_used)]

use super::{RENDERER, RenderOpts};
use deckcraft_color::Rgba;
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::{Effects, Presentation, Shape, ShapeId, Xfrm};

/// A 40 × 40 pt square at (100, 100) filled `rgb`, no outline, extruded 36 pt under `camera` / `rig`
/// (`None`: no 3-D at all).
fn deck(rgb: (u8, u8, u8), three_d: Option<(&str, &str)>) -> Presentation {
    let raw = three_d.map(|(camera, rig)| {
        format!(r#"<a:scene3d><a:camera prst="{camera}"/><a:lightRig rig="{rig}" dir="t"/></a:scene3d><a:sp3d extrusionH="457200"/>"#)
    });
    let s = Shape {
        id: ShapeId(901),
        xfrm: Some(Xfrm::new(100.0, 100.0, 40.0, 40.0)),
        fill: Some(Fill::solid(ColorRef::rgb(Rgba::rgb(rgb.0, rgb.1, rgb.2)))),
        line: Some(Line { fill: Some(Fill::None), ..Default::default() }),
        effects: raw.map(|r| Effects { raw3d: Some(r), ..Default::default() }),
        ..Default::default()
    };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![s];
    p
}

/// A pixel well inside the front face, clear of the sides for every oblique direction.
fn face(p: &Presentation) -> [u8; 4] {
    let img = RENDERER.with(|r| r.borrow_mut().slide(p, &p.slides[0], 0, &RenderOpts { scale: 1.0, ..Default::default() }));
    img.pixel(120, 120)
}

fn assert_near(got: [u8; 4], want: (u8, u8, u8), what: &str) {
    let d = |a: u8, b: u8| (a as i32 - b as i32).abs();
    assert!(
        d(got[0], want.0) <= 5 && d(got[1], want.1) <= 5 && d(got[2], want.2) <= 5,
        "{what}: front face {:02X}{:02X}{:02X}, want about {:02X}{:02X}{:02X}",
        got[0],
        got[1],
        got[2],
        want.0,
        want.1,
        want.2
    );
}

#[test]
fn legacy_flat3_face_light_blue_bottom_left() {
    // PowerPoint: 99CCFF under legacyObliqueBottomLeft draws 7299BF.
    let p = deck((0x99, 0xCC, 0xFF), Some(("legacyObliqueBottomLeft", "legacyFlat3")));
    assert_near(face(&p), (0x72, 0x99, 0xBF), "99CCFF bottom-left");
}

#[test]
fn legacy_flat3_face_pink_top_left() {
    // PowerPoint: FF9999 under legacyObliqueTopLeft draws C17474.
    let p = deck((0xFF, 0x99, 0x99), Some(("legacyObliqueTopLeft", "legacyFlat3")));
    assert_near(face(&p), (0xC1, 0x74, 0x74), "FF9999 top-left");
}

#[test]
fn legacy_flat3_face_white_and_cream_top_right() {
    // PowerPoint: FFFFFF -> C1C1C1 and FFF4C5 -> BFB794 under legacyObliqueTopRight.
    let p = deck((0xFF, 0xFF, 0xFF), Some(("legacyObliqueTopRight", "legacyFlat3")));
    assert_near(face(&p), (0xC1, 0xC1, 0xC1), "FFFFFF top-right");
    let p = deck((0xFF, 0xF4, 0xC5), Some(("legacyObliqueTopRight", "legacyFlat3")));
    assert_near(face(&p), (0xBF, 0xB7, 0x94), "FFF4C5 top-right");
}

#[test]
fn no_3d_face_is_the_fill() {
    let p = deck((0x99, 0xCC, 0xFF), None);
    assert_near(face(&p), (0x99, 0xCC, 0xFF), "no 3-D");
}
