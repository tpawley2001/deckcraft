//! 3-D text under a legacy oblique camera (`bodyPr` `a:scene3d` camera `legacyOblique…` +
//! `a:sp3d extrusionH`, ECMA-376 Part 1 §21.1.2.1.1, §20.1.5.5, §20.1.10.47): the letters keep
//! their place and their extruded sides are drawn behind them, swept to the back face, which is the
//! face moved by half the depth along the preset's direction on the page. Measured on PowerPoint's
//! PDF of legacy 3-D WordArt: an 18 pt deep `legacyObliqueTopLeft` extrusion reaches 6 pt left of
//! and 6 pt above the letters (18 × 0.5 × cos 45° = 6.36); a 10 pt deep `legacyObliqueRight` one
//! reaches ~5 pt to the right and no higher or lower. The sides take `extrusionClr`, else the
//! letters' own fill colour.
#![allow(clippy::unwrap_used)]

use super::{Image, RENDERER, RenderOpts};
use deckcraft_color::Rgba;
use deckcraft_model::style::{ColorRef, Fill};
use deckcraft_model::text::TextBody;
use deckcraft_model::{Presentation, Shape, ShapeId, Xfrm};

const DIAG_18PT: f64 = 18.0 * 0.5 * std::f64::consts::FRAC_1_SQRT_2;

fn raw(camera: &str, depth_emu: u32, color: Option<&str>) -> String {
    let clr = color.map(|c| format!(r#"<a:extrusionClr><a:srgbClr val="{c}"/></a:extrusionClr>"#));
    let sp3d = match clr {
        Some(c) => format!(r#"<a:sp3d extrusionH="{depth_emu}">{c}</a:sp3d>"#),
        None => format!(r#"<a:sp3d extrusionH="{depth_emu}"/>"#),
    };
    format!(r#"<a:scene3d><a:camera prst="{camera}"/><a:lightRig rig="legacyFlat3" dir="t"/></a:scene3d>{sp3d}"#)
}

/// A text box at (100, 100) pt, 400 × 250 pt, one 96 pt "H" filled `fill`, no outline, `raw3d` as
/// its body's 3-D.
fn deck(fill: Rgba, raw3d: Option<String>) -> Presentation {
    let mut t = TextBody::from_text("H");
    for p in &mut t.paragraphs {
        for r in &mut p.runs {
            r.props.size = Some(96.0);
            r.props.fill = Some(Fill::solid(ColorRef::rgb(fill)));
        }
    }
    t.body.wrap = Some(false);
    t.body.raw3d = raw3d;
    let s = Shape { id: ShapeId(902), xfrm: Some(Xfrm::new(100.0, 100.0, 400.0, 250.0)), text_box: true, text: Some(t), ..Default::default() };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![s];
    p
}

fn render(p: &Presentation) -> Image {
    RENDERER.with(|r| r.borrow_mut().slide(p, &p.slides[0], 0, &RenderOpts { scale: 1.0, ..Default::default() }))
}

/// Bounding box (min x, min y, max x + 1, max y + 1) in pt of the pixels passing `hit`, inside the box.
fn bbox(img: &Image, hit: impl Fn([u8; 4]) -> bool) -> Option<(f64, f64, f64, f64)> {
    let mut b: Option<(u32, u32, u32, u32)> = None;
    for y in 90..360u32 {
        for x in 90..510u32 {
            if hit(img.pixel(x, y)) {
                b = Some(match b {
                    None => (x, y, x + 1, y + 1),
                    Some((a, c, d, e)) => (a.min(x), c.min(y), d.max(x + 1), e.max(y + 1)),
                });
            }
        }
    }
    b.map(|(a, c, d, e)| (f64::from(a), f64::from(c), f64::from(d), f64::from(e)))
}

fn ink(c: [u8; 4]) -> bool {
    u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2]) < 700
}

fn bluish(c: [u8; 4]) -> bool {
    i32::from(c[2]) - i32::from(c[0]) > 40 && c[1] < 200
}

const YELLOW: Rgba = Rgba::rgb(255, 255, 0);

#[test]
fn top_left_sides_reach_half_the_depth_up_and_left() {
    let flat = bbox(&render(&deck(Rgba::rgb(0, 0, 0), None)), ink).expect("the letter is drawn");
    let img = render(&deck(Rgba::rgb(0, 0, 0), Some(raw("legacyObliqueTopLeft", 228_600, Some("0066CC")))));
    let all = bbox(&img, ink).expect("drawn");
    assert!((flat.0 - all.0 - DIAG_18PT).abs() <= 1.5, "left reach {:.1}, want {DIAG_18PT:.2} (flat {flat:?}, 3-D {all:?})", flat.0 - all.0);
    assert!((flat.1 - all.1 - DIAG_18PT).abs() <= 1.5, "upward reach {:.1}, want {DIAG_18PT:.2} (flat {flat:?}, 3-D {all:?})", flat.1 - all.1);
    assert!((all.2 - flat.2).abs() <= 1.0 && (all.3 - flat.3).abs() <= 1.0, "the face stays put: flat {flat:?}, 3-D {all:?}");
}

#[test]
fn sides_take_the_extrusion_colour_behind_the_face() {
    let flat = bbox(&render(&deck(YELLOW, None)), ink).expect("the letter is drawn");
    let img = render(&deck(YELLOW, Some(raw("legacyObliqueTopLeft", 228_600, Some("0066CC")))));
    let blue = bbox(&img, bluish).expect("blue extrusion sides are drawn");
    assert!(blue.0 < flat.0 - 3.0 && blue.1 < flat.1 - 3.0, "sides up and left of the face: sides {blue:?}, face {flat:?}");
    // The face is drawn over the sides: the middle of the H's left stem stays yellow.
    let (x, y) = ((flat.0 + 4.0) as u32, ((flat.1 + flat.3) / 2.0) as u32);
    let c = img.pixel(x, y);
    assert!(c[0] > 200 && c[1] > 200 && c[2] < 100, "face pixel at ({x}, {y}) is {c:?}, want yellow");
}

#[test]
fn right_camera_sweeps_right_only() {
    let flat = bbox(&render(&deck(Rgba::rgb(0, 0, 0), None)), ink).expect("drawn");
    let img = render(&deck(Rgba::rgb(0, 0, 0), Some(raw("legacyObliqueRight", 127_000, Some("663300")))));
    let all = bbox(&img, ink).expect("drawn");
    assert!((all.2 - flat.2 - 5.0).abs() <= 1.5, "right reach {:.1}, want 5 (flat {flat:?}, 3-D {all:?})", all.2 - flat.2);
    assert!((all.1 - flat.1).abs() <= 1.0 && (all.3 - flat.3).abs() <= 1.0, "no reach up or down: flat {flat:?}, 3-D {all:?}");
    assert!((all.0 - flat.0).abs() <= 1.0, "no reach left: flat {flat:?}, 3-D {all:?}");
}

#[test]
fn sides_without_extrusion_colour_take_the_letter_fill() {
    let red = Rgba::rgb(204, 0, 0);
    let flat = bbox(&render(&deck(red, None)), ink).expect("drawn");
    let img = render(&deck(red, Some(raw("legacyObliqueTopLeft", 228_600, None))));
    let reddish = |c: [u8; 4]| i32::from(c[0]) - i32::from(c[1]) > 40 && i32::from(c[0]) - i32::from(c[2]) > 40;
    let r = bbox(&img, reddish).expect("drawn");
    assert!(flat.0 - r.0 >= 3.0 && flat.1 - r.1 >= 3.0, "red sides up and left: {r:?} vs face {flat:?}");
}

#[test]
fn front_camera_draws_no_sides() {
    let flat = bbox(&render(&deck(YELLOW, None)), ink).expect("drawn");
    let img = render(&deck(YELLOW, Some(raw("legacyObliqueFront", 228_600, Some("0066CC")))));
    assert!(bbox(&img, bluish).is_none(), "legacyObliqueFront shows none of the depth");
    let all = bbox(&img, ink).expect("drawn");
    assert!((all.0 - flat.0).abs() <= 1.0 && (all.1 - flat.1).abs() <= 1.0, "unchanged: {all:?} vs {flat:?}");
}
