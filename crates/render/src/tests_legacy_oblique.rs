//! Legacy oblique cameras (`a:camera prst="legacyOblique…"`, ECMA-376 Part 1 20.1.10.47): a parallel
//! oblique projection. The front face draws where it is; the back face is the same outline moved by
//! half the extrusion depth towards the preset's direction (TopRight: 45° up and to the right), and
//! the sides join the two. Measured on PowerPoint's PDF of a legacy deck with default 3-D (36 pt
//! depth): the back face of a 30 pt ellipse sits +12.5 pt right and 12 pt up (36 × 0.5 × cos 45° =
//! 12.73).
#![allow(clippy::unwrap_used)]

use super::{RENDERER, RenderOpts};
use deckcraft_color::Rgba;
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::{Effects, Presentation, Shape, ShapeId, Xfrm};

const WHITE: [u8; 4] = [255, 255, 255, 255];

/// A 40 × 40 pt red square at (100, 100), no outline, extruded 36 pt (457200 EMU) under `camera`.
fn deck(camera: &str) -> Presentation {
    let raw = format!(r#"<a:scene3d><a:camera prst="{camera}"/><a:lightRig rig="legacyFlat3" dir="t"/></a:scene3d><a:sp3d extrusionH="457200"/>"#);
    let s = Shape {
        id: ShapeId(900),
        xfrm: Some(Xfrm::new(100.0, 100.0, 40.0, 40.0)),
        fill: Some(Fill::solid(ColorRef::rgb(Rgba::rgb(255, 0, 0)))),
        line: Some(Line { fill: Some(Fill::None), ..Default::default() }),
        effects: Some(Effects { raw3d: Some(raw), ..Default::default() }),
        ..Default::default()
    };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![s];
    p
}

fn px(p: &Presentation, x: u32, y: u32) -> [u8; 4] {
    let img = RENDERER.with(|r| r.borrow_mut().slide(p, &p.slides[0], 0, &RenderOpts { scale: 1.0, ..Default::default() }));
    img.pixel(x, y)
}

/// The front face's red, give or take the light rig's shading of it (PowerPoint lights a legacy face to about 0.75 x).
fn is_red(c: [u8; 4]) -> bool {
    c[0] > 170 && c[1] < 60 && c[2] < 60
}

#[test]
fn legacy_oblique_top_right_draws_the_sides_up_and_right() {
    let p = deck("legacyObliqueTopRight");
    // Back face offset (+12.73, -12.73): the right side spans x 140..152.7; at x = 146 it covers
    // y ≈ 94.3..134.3. The top side spans y 87.3..100; at y = 93 it covers x ≈ 107.3..147.3.
    assert_ne!(px(&p, 146, 110), WHITE, "the right side of the extrusion is drawn");
    assert_ne!(px(&p, 120, 93), WHITE, "the top side of the extrusion is drawn");
    assert!(is_red(px(&p, 120, 120)), "the front face stays where it is");
    assert_eq!(px(&p, 86, 110), WHITE, "nothing to the left: the depth goes right");
    assert_eq!(px(&p, 120, 147), WHITE, "nothing below: the depth goes up");
    assert_eq!(px(&p, 146, 138), WHITE, "below the slanted right side");
    assert_eq!(px(&p, 158, 100), WHITE, "beyond the back face (12.7 pt, not the full 36 pt)");
}

#[test]
fn legacy_oblique_guard_front_camera_draws_no_depth() {
    let p = deck("orthographicFront");
    assert_eq!(px(&p, 146, 110), WHITE, "an extrusion pointing at the viewer shows nothing");
    assert!(is_red(px(&p, 120, 120)), "the front face draws");
}
