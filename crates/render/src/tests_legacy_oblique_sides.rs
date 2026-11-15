//! Legacy oblique 3-D sides (`a:camera prst="legacyObliqueTopRight"` with the `legacyFlat3` rig, as
//! PowerPoint 97-2003 3-D shapes import): which colour the sides take and how the rig shades them.
//!
//! Measured on PowerPoint's PDF export of legacy decks:
//! - an unfilled rectangle with a 2 pt CC0000 outline draws its top side 760000 (0.58 x) and its
//!   right side B10000 (0.87 x): the sides take the line colour;
//! - a FFFF66 shape with a FFFF66 extrusion colour draws its top side 96963B (0.59 x);
//! - an unfilled shape without an outline draws no sides at all.
//!
//! The deck: a 60 x 60 pt square at (100, 100), extruded 36 pt, so the back face sits 12.7 pt up
//! and to the right. (130, 94) is inside the top side, (166, 125) inside the right side.
#![allow(clippy::unwrap_used)]

use super::{RENDERER, RenderOpts};
use deckcraft_color::Rgba;
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::{Effects, Presentation, Shape, ShapeId, Xfrm};

const TOP: (u32, u32) = (130, 94);
const RIGHT: (u32, u32) = (166, 125);

fn deck(fill: Fill, line: Line, extrusion_clr: Option<&str>) -> Presentation {
    let ex = match extrusion_clr {
        Some(c) => format!(r#"<a:sp3d extrusionH="457200"><a:extrusionClr><a:srgbClr val="{c}"/></a:extrusionClr></a:sp3d>"#),
        None => r#"<a:sp3d extrusionH="457200"/>"#.to_string(),
    };
    let raw = format!(r#"<a:scene3d><a:camera prst="legacyObliqueTopRight"/><a:lightRig rig="legacyFlat3" dir="t"/></a:scene3d>{ex}"#);
    let s = Shape {
        id: ShapeId(901),
        xfrm: Some(Xfrm::new(100.0, 100.0, 60.0, 60.0)),
        fill: Some(fill),
        line: Some(line),
        effects: Some(Effects { raw3d: Some(raw), ..Default::default() }),
        ..Default::default()
    };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![s];
    p
}

fn solid(r: u8, g: u8, b: u8) -> Fill {
    Fill::solid(ColorRef::rgb(Rgba::rgb(r, g, b)))
}

fn no_line() -> Line {
    Line { fill: Some(Fill::None), ..Default::default() }
}

fn px(p: &Presentation, at: (u32, u32)) -> [u8; 4] {
    let img = RENDERER.with(|r| r.borrow_mut().slide(p, &p.slides[0], 0, &RenderOpts { scale: 1.0, ..Default::default() }));
    img.pixel(at.0, at.1)
}

fn near(got: [u8; 4], want: [u8; 3], tol: i32, what: &str) {
    let ok = (0..3).all(|i| (i32::from(got[i]) - i32::from(want[i])).abs() <= tol);
    assert!(ok, "{what}: got {:?}, want {:?} +/- {tol}", &got[..3], want);
}

#[test]
fn unfilled_shape_sides_take_the_line_colour_shaded_like_powerpoint() {
    let line = Line { fill: Some(solid(0xCC, 0, 0)), width: Some(2.0), ..Default::default() };
    let p = deck(Fill::None, line, None);
    // PowerPoint: top 760000, right B10000.
    near(px(&p, TOP), [0x76, 0, 0], 20, "top side of an unfilled, red-outlined box");
    near(px(&p, RIGHT), [0xB1, 0, 0], 20, "right side of an unfilled, red-outlined box");
}

#[test]
fn unfilled_shape_without_an_outline_draws_no_sides() {
    let p = deck(Fill::None, no_line(), None);
    assert_eq!(px(&p, TOP), [255, 255, 255, 255], "no top side: nothing to colour it with");
    assert_eq!(px(&p, RIGHT), [255, 255, 255, 255], "no right side: nothing to colour it with");
}

#[test]
fn filled_shape_top_side_is_darker_than_its_right_side() {
    let p = deck(solid(255, 0, 0), no_line(), None);
    // 0.58 x and 0.87 x of FF.
    near(px(&p, TOP), [148, 0, 0], 20, "top side of a red box");
    near(px(&p, RIGHT), [222, 0, 0], 20, "right side of a red box");
}

#[test]
fn extrusion_colour_wins_and_is_shaded_the_same_way() {
    let p = deck(solid(255, 0, 0), no_line(), Some("FFFF66"));
    // PowerPoint: FFFF66 sides draw 96963B on top.
    near(px(&p, TOP), [0x96, 0x96, 0x3B], 20, "top side in the extrusion colour");
}
