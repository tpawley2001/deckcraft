//! Blinds, Checkerboard, Random Bars and Wheel reveal the shape through their pattern at full
//! opacity (ECMA-376 Part 1 §19.5.3 `p:animEffect` filters `blinds`, `checkerboard`,
//! `randombar`, `wheel`), instead of fading it in.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use deckcraft_anim::{AnimState, Timeline};
use deckcraft_model::{AnimClass, AnimStart, Animation, Shape, ShapeId, Slide, Xfrm};

const W: f64 = 960.0;
const H: f64 = 540.0;

/// State of the one shape halfway (`t` seconds into a 1 s effect) through `effect`/`option`.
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

/// Share of a 120 x 120 sample grid the state reveals.
fn coverage(s: &AnimState) -> f64 {
    let n = 120;
    let mut hit = 0;
    for i in 0..n {
        for j in 0..n {
            let (u, v) = ((i as f64 + 0.5) / n as f64, (j as f64 + 0.5) / n as f64);
            if s.reveals(u, v) {
                hit += 1;
            }
        }
    }
    hit as f64 / (n * n) as f64
}

#[test]
fn clip_only_states_reveal_their_rectangle() {
    // Guard: the existing Wipe keeps working through `reveals`.
    let s = state(AnimClass::Entrance, "wipe", "l", 0.5);
    assert!(s.reveals(0.02, 0.5));
    assert!(!s.reveals(0.98, 0.5));
    assert!(AnimState::default().reveals(0.3, 0.7));
}

#[test]
fn blinds_show_six_slats_at_full_opacity() {
    for (option, vertical) in [("horz", false), ("", false), ("vert", true)] {
        let s = state(AnimClass::Entrance, "blinds", option, 0.5);
        assert!((s.opacity - 1.0).abs() < 1e-9, "blinds {option:?} must not fade (opacity {})", s.opacity);
        for k in 0..6 {
            let start = k as f64 / 6.0;
            let (near, far) = (start + 0.005, start + 1.0 / 6.0 - 0.005);
            let at = |a: f64| if vertical { s.reveals(a, 0.5) } else { s.reveals(0.5, a) };
            assert!(at(near), "blinds {option:?}: slat {k} shows its leading edge");
            assert!(!at(far), "blinds {option:?}: slat {k} hides its trailing edge halfway through");
            // Across the slats the pattern does not depend on the other coordinate.
            let other = |b: f64| if vertical { s.reveals(near, b) } else { s.reveals(b, near) };
            assert!(other(0.05) && other(0.95));
        }
    }
}

#[test]
fn checkerboard_reveals_part_of_the_shape_without_fading() {
    for option in ["across", "down"] {
        let mid = state(AnimClass::Entrance, "checkerboard", option, 0.5);
        assert!((mid.opacity - 1.0).abs() < 1e-9, "checkerboard {option} must not fade");
        let c = coverage(&mid);
        assert!(c > 0.2 && c < 0.8, "checkerboard {option} halfway covers {c}");
        let early = coverage(&state(AnimClass::Entrance, "checkerboard", option, 0.2));
        let late = coverage(&state(AnimClass::Entrance, "checkerboard", option, 0.9));
        assert!(early < c && c < late, "checkerboard {option} grows: {early} {c} {late}");
    }
}

#[test]
fn random_bars_are_deterministic_and_monotone() {
    for (option, vertical) in [("horz", false), ("vert", true)] {
        let a = state(AnimClass::Entrance, "randomBars", option, 0.3);
        let b = state(AnimClass::Entrance, "randomBars", option, 0.7);
        assert!((b.opacity - 1.0).abs() < 1e-9, "random bars {option} must not fade");
        let (ca, cb) = (coverage(&a), coverage(&b));
        assert!(ca > 0.05 && ca < cb && cb < 0.95, "random bars {option}: {ca} then {cb}");
        assert_eq!(coverage(&state(AnimClass::Entrance, "randomBars", option, 0.3)), ca, "same time, same bars");
        for i in 0..200 {
            let x = (i as f64 + 0.5) / 200.0;
            let (pa, pb) = if vertical { (a.reveals(x, 0.5), b.reveals(x, 0.5)) } else { (a.reveals(0.5, x), b.reveals(0.5, x)) };
            assert!(!pa || pb, "random bars {option}: a bar shown at 0.3 s stays shown at 0.7 s (line {i})");
            // A bar spans the whole shape the other way.
            let across = if vertical { a.reveals(x, 0.02) == a.reveals(x, 0.98) } else { a.reveals(0.02, x) == a.reveals(0.98, x) };
            assert!(across);
        }
    }
}

#[test]
fn wheel_sweeps_clockwise_from_twelve() {
    // One spoke, a quarter of the way round at most halfway through: the upper-right quadrant
    // near 12 o'clock is shown, the area just anticlockwise of 12 o'clock is not.
    let s = state(AnimClass::Entrance, "wheel", "1", 0.5);
    assert!((s.opacity - 1.0).abs() < 1e-9, "wheel must not fade");
    assert!(s.reveals(0.52, 0.1), "just clockwise of 12 o'clock");
    assert!(!s.reveals(0.48, 0.1), "just anticlockwise of 12 o'clock");
    let c = coverage(&s);
    assert!(c > 0.2 && c < 0.8, "wheel 1 halfway covers {c}");
    // Four spokes: each quarter starts its own wedge (12, 3, 6 and 9 o'clock).
    let s4 = state(AnimClass::Entrance, "wheel", "4", 0.5);
    assert!(s4.reveals(0.52, 0.1) && !s4.reveals(0.48, 0.1));
    assert!(s4.reveals(0.9, 0.52) && !s4.reveals(0.9, 0.48), "3 o'clock spoke");
    assert!(s4.reveals(0.48, 0.9) && !s4.reveals(0.52, 0.9), "6 o'clock spoke");
    assert!(s4.reveals(0.1, 0.48) && !s4.reveals(0.1, 0.52), "9 o'clock spoke");
}

#[test]
fn exit_forms_hide_through_the_same_pattern() {
    for (entrance, exit, option) in [
        ("blinds", "blindsOut", "horz"),
        ("checkerboard", "checkerboardOut", "across"),
        ("randomBars", "randomBarsOut", "vert"),
        ("wheel", "wheelOut", "2"),
    ] {
        let s = state(AnimClass::Exit, exit, option, 0.25);
        assert!((s.opacity - 1.0).abs() < 1e-9, "{exit} must not fade");
        let c = coverage(&s);
        assert!(c > 0.05 && c < 0.999, "{exit} a quarter of the way through covers {c}");
        let later = coverage(&state(AnimClass::Exit, exit, option, 0.75));
        assert!(later < c, "{exit} shows less as it goes: {c} then {later}");
        // The entrance grows where the exit shrinks.
        let e1 = coverage(&state(AnimClass::Entrance, entrance, option, 0.25));
        let e2 = coverage(&state(AnimClass::Entrance, entrance, option, 0.75));
        assert!(e1 < e2);
    }
}

#[test]
fn dissolve_still_fades() {
    // Guard: Dissolve is out of scope and keeps its fade.
    let s = state(AnimClass::Entrance, "dissolve", "", 0.5);
    assert!(s.opacity < 0.999);
}
