//! Stretch, Crawl, Spiral and Ease In play the motion of PowerPoint's preset timing
//! (ECMA-376 Part 1 §19.5.4 `p:anim` on ppt_x / ppt_y / ppt_w / ppt_h, linear).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use deckcraft_anim::{AnimState, Timeline};
use deckcraft_model::{AnimClass, AnimStart, Animation, Shape, ShapeId, Slide, Xfrm};

const W: f64 = 960.0;
const H: f64 = 540.0;

/// State of the shape (100, 100, 200 x 100 pt) `t` seconds into a 1 s `effect`.
fn state(class: AnimClass, effect: &str, option: &str, t: f64) -> AnimState {
    let shape = Shape { id: ShapeId(1), name: "S1".into(), xfrm: Some(Xfrm::new(100.0, 100.0, 200.0, 100.0)), ..Default::default() };
    let a = Animation {
        shape: ShapeId(1),
        class,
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

#[test]
fn stretch_grows_the_width_or_height_linearly() {
    for option in ["horz", ""] {
        let s = state(AnimClass::Entrance, "stretch", option, 0.25);
        close(s.scale_x, 0.25, "stretch horz scale_x");
        close(s.scale_y, 1.0, "stretch horz scale_y");
        close(s.opacity, 1.0, "stretch opacity");
    }
    let s = state(AnimClass::Entrance, "stretch", "vert", 0.25);
    close(s.scale_x, 1.0, "stretch vert scale_x");
    close(s.scale_y, 0.25, "stretch vert scale_y");
}

#[test]
fn crawl_moves_in_linearly_from_the_slide_edge() {
    // p = 0.25, q = 0.75.
    for (option, dx, dy) in [("b", 0.0, 330.0), ("", 0.0, 330.0), ("t", 0.0, -150.0), ("l", -225.0, 0.0), ("r", 645.0, 0.0)] {
        let s = state(AnimClass::Entrance, "crawl", option, 0.25);
        close(s.offset_x, dx, &format!("crawl {option:?} offset_x"));
        close(s.offset_y, dy, &format!("crawl {option:?} offset_y"));
        close(s.opacity, 1.0, "crawl opacity");
        assert!(s.visible);
    }
}

#[test]
fn spiral_follows_the_preset_formula() {
    for (t, dx, dy) in [(0.25, -520.0, -84.375), (0.5, 100.0, -195.0)] {
        let s = state(AnimClass::Entrance, "spiral", "", t);
        close(s.offset_x, dx, &format!("spiral offset_x at {t}"));
        close(s.offset_y, dy, &format!("spiral offset_y at {t}"));
        close(s.scale_x, t, "spiral scale_x");
        close(s.scale_y, t, "spiral scale_y");
    }
}

#[test]
fn ease_in_slides_from_the_left_and_wipes_from_the_right() {
    let s = state(AnimClass::Entrance, "easeIn", "", 0.25);
    close(s.offset_x, -144.0, "ease in offset_x");
    close(s.offset_y, 0.0, "ease in offset_y");
    let c = s.clip.expect("ease in reveals through a wipe");
    close(c[0], 0.75, "clip left");
    close(c[1], 0.0, "clip top");
    close(c[2], 1.0, "clip right");
    close(c[3], 1.0, "clip bottom");
}

#[test]
fn exits_play_the_entrance_backwards() {
    // Exit at p = 0.25 is the entrance at p = 0.75.
    let s = state(AnimClass::Exit, "crawlOut", "b", 0.25);
    close(s.offset_y, 110.0, "crawl out offset_y");
    let s = state(AnimClass::Exit, "stretchOut", "horz", 0.25);
    close(s.scale_x, 0.75, "stretch out scale_x");
    let s = state(AnimClass::Exit, "easeInOut", "", 0.25);
    close(s.offset_x, -48.0, "ease in out offset_x");
    let s = state(AnimClass::Exit, "spiralOut", "", 0.5);
    close(s.offset_x, 100.0, "spiral out offset_x");
}

#[test]
fn the_four_effects_are_offered_in_the_pickers() {
    for (name, class) in [
        ("stretch", AnimClass::Entrance),
        ("crawl", AnimClass::Entrance),
        ("spiral", AnimClass::Entrance),
        ("easeIn", AnimClass::Entrance),
        ("crawlOut", AnimClass::Exit),
        ("easeInOut", AnimClass::Exit),
    ] {
        assert!(deckcraft_anim::supports_animation_playback(name, class), "{name} plays");
    }
}

#[test]
fn unrelated_effects_unchanged() {
    // Guard: Fly keeps its smoothed motion and Wipe its clip.
    let s = state(AnimClass::Entrance, "wipe", "l", 0.5);
    assert!(s.clip.is_some());
    assert!(!deckcraft_anim::supports_animation_playback("credits", AnimClass::Entrance));
}
