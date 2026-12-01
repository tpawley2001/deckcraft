//! Boomerang and Basic Zoom entrances play the behaviours PowerPoint writes for these presets
//! (ECMA-376 Part 1 §19.5.4 `p:anim` on ppt_x / ppt_y / ppt_w / style.rotation, §19.5.29
//! `p:animEffect` fade, with `p:cTn` accel / decel as in `deckcraft_anim::ease`).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use deckcraft_anim::{AnimState, Timeline};
use deckcraft_model::{AnimClass, AnimStart, Animation, Shape, ShapeId, Slide, Xfrm};

const W: f64 = 960.0;
const H: f64 = 540.0;

/// State of the shape (100, 100, 200 x 100 pt) `t` seconds into a 1 s entrance `effect`.
fn state(effect: &str, option: &str, t: f64) -> AnimState {
    let shape = Shape { id: ShapeId(1), name: "S1".into(), xfrm: Some(Xfrm::new(100.0, 100.0, 200.0, 100.0)), ..Default::default() };
    let a = Animation {
        shape: ShapeId(1),
        class: AnimClass::Entrance,
        effect: effect.into(),
        option: option.into(),
        start: AnimStart::OnClick,
        duration_ms: 1000,
        ..Default::default()
    };
    let slide = Slide { shapes: vec![shape], animations: vec![a], ..Default::default() };
    Timeline::new(&slide, W, H).state(ShapeId(1), None, 0, t)
}

fn close(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() < 1e-6, "{what}: got {a}, want {b}");
}

/// Boomerang over 1 s: first half (decel 0.5) turns -90 -> 0 deg, narrows to 5 % width, moves in
/// from +0.4 slide widths and from -0.2 to +0.1 slide heights; second half (accel 0.5) widens back
/// and drops +0.1 -> 0; the whole 1 s fades in (decel 0.5).
#[test]
fn boomerang_follows_the_preset_timing() {
    // t = 0.125 s: first-half progress ease(0.25, 0, .5) = 1/3; fade ease(0.125, 0, .5) = 1/6.
    let s = state("boomerang", "", 0.125);
    close(s.rotate, -60.0, "rotate at 0.125");
    close(s.scale_x, 1.0 - 0.95 / 3.0, "scale_x at 0.125");
    close(s.scale_y, 1.0, "scale_y at 0.125");
    close(s.offset_x, 256.0, "offset_x at 0.125");
    close(s.offset_y, -54.0, "offset_y at 0.125");
    close(s.opacity, 1.0 / 6.0, "opacity at 0.125");
    assert!(s.visible);
    // t = 0.625 s: second-half progress ease(0.25, .5, 0) = 1/12; fade ease(0.625, 0, .5) = 0.8125.
    let s = state("boomerang", "", 0.625);
    close(s.rotate, 0.0, "rotate at 0.625");
    close(s.scale_x, 0.05 + 0.95 / 12.0, "scale_x at 0.625");
    close(s.offset_x, 0.0, "offset_x at 0.625");
    close(s.offset_y, 49.5, "offset_y at 0.625");
    close(s.opacity, 0.8125, "opacity at 0.625");
    // End: the shape is at rest.
    let s = state("boomerang", "", 1.0);
    for (v, want, what) in [
        (s.rotate, 0.0, "rotate"),
        (s.scale_x, 1.0, "scale_x"),
        (s.offset_x, 0.0, "offset_x"),
        (s.offset_y, 0.0, "offset_y"),
        (s.opacity, 1.0, "opacity"),
    ] {
        close(v, want, &format!("{what} at end"));
    }
}

/// Basic Zoom In grows width and height linearly from nothing; In Slightly from 2/3; no fade.
#[test]
fn basic_zoom_in_grows_linearly() {
    for (option, from) in [("in", 0.0), ("", 0.0), ("inSlightly", 2.0 / 3.0)] {
        let s = state("basicZoom", option, 0.25);
        let want = from + (1.0 - from) * 0.25;
        close(s.scale_x, want, &format!("basicZoom {option:?} scale_x"));
        close(s.scale_y, want, &format!("basicZoom {option:?} scale_y"));
        close(s.offset_x, 0.0, "basicZoom offset_x");
        close(s.offset_y, 0.0, "basicZoom offset_y");
        close(s.opacity, 1.0, "basicZoom opacity");
        assert!(s.visible);
    }
}

#[test]
fn in_slightly_is_subtype_272() {
    assert_eq!(deckcraft_model::anim::subtype_from_option("basicZoom", "inSlightly"), Some(272));
    assert_eq!(deckcraft_model::anim::option_from_subtype("basicZoom", 272), "inSlightly");
}

#[test]
fn the_two_entrances_are_offered_in_the_pickers() {
    for name in ["boomerang", "basicZoom"] {
        assert!(deckcraft_anim::supports_animation_playback(name, AnimClass::Entrance), "{name} plays");
    }
    // Their exits were not measured and stay as they are.
    assert!(!deckcraft_anim::supports_animation_playback("credits", AnimClass::Entrance));
}
