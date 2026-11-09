//! Emphasis amounts (`TimeRotationBehaviorAtom` 0xF138, `TimeScaleBehaviorAtom` 0xF139) and
//! "dim to colour" after animation (`TimeColorBehaviorAtom` 0xF135 in an after-effect
//! `TimeSubEffectContainer`) read from the PowerPoint 2002+ timing tree ([MS-PPT] 2.8).
//! Child module of `tests_pp10`: reuses its record builders.
#![allow(clippy::unwrap_used)]

use super::*;

const ROTATION_CONTAINER: u16 = 0xF12F;
const ROTATION: u16 = 0xF138;
const SCALE_CONTAINER: u16 = 0xF130;
const SCALE: u16 = 0xF139;
const COLOR_CONTAINER: u16 = 0xF12C;
const COLOR: u16 = 0xF135;
const SUB_EFFECT: u16 = 0xF145;

/// Spin preset id 8, Grow/Shrink 6 (emphasis).
const SPIN: i32 = 8;
const GROW_SHRINK: i32 = 6;

fn common(spid: u32) -> Vec<u8> {
    container(BEHAVIOR_CONTAINER, 0, &[atom(BEHAVIOR, 0, &[0; 16]), target(0, spid, (0, 0))])
}

/// A behaviour time node holding a rotation behaviour (`flags`, `by` degrees).
fn rotation(spid: u32, flags: u32, by: f32, dur: i32) -> Vec<u8> {
    let mut a = Vec::new();
    a.extend_from_slice(&flags.to_le_bytes());
    for v in [by, 0.0, 0.0] {
        a.extend_from_slice(&v.to_le_bytes());
    }
    a.extend_from_slice(&0u32.to_le_bytes());
    let rot = container(ROTATION_CONTAINER, 0, &[atom(ROTATION, 0, &a), common(spid)]);
    container(EXT_TIME_NODE, 0, &[node_atom(BEHAVIOUR, Some(dur)), begin(0), rot])
}

/// A behaviour time node holding a scale behaviour (`flags`, `x_by`/`y_by` percent).
fn scale(spid: u32, flags: u32, x_by: f32, y_by: f32, dur: i32) -> Vec<u8> {
    let mut a = Vec::new();
    a.extend_from_slice(&flags.to_le_bytes());
    for v in [x_by, y_by, 0.0, 0.0, 0.0, 0.0] {
        a.extend_from_slice(&v.to_le_bytes());
    }
    a.extend_from_slice(&[0u8; 4]);
    let sc = container(SCALE_CONTAINER, 0, &[atom(SCALE, 0, &a), common(spid)]);
    container(EXT_TIME_NODE, 0, &[node_atom(BEHAVIOUR, Some(dur)), begin(0), sc])
}

/// An after-effect sub-effect colouring `spid` to `(model, c0, c1, c2)`, "to" flag per `to_used`.
fn dim(spid: u32, after_effect: bool, to_used: bool, model: u32, c: [i32; 3]) -> Vec<u8> {
    let mut a = Vec::new();
    let flags: u32 = if to_used { 0x04 } else { 0 };
    a.extend_from_slice(&flags.to_le_bytes());
    a.extend_from_slice(&0u32.to_le_bytes()); // colorSpace
    a.extend_from_slice(&0u32.to_le_bytes()); // colorDirection
    a.extend_from_slice(&[0u8; 16]); // byColor
    a.extend_from_slice(&[0u8; 16]); // fromColor
    a.extend_from_slice(&model.to_le_bytes());
    for v in c {
        a.extend_from_slice(&v.to_le_bytes());
    }
    assert_eq!(a.len(), 60);
    let clr = container(COLOR_CONTAINER, 0, &[atom(COLOR, 0, &a), common(spid)]);
    container(SUB_EFFECT, 0, &[node_atom(BEHAVIOUR, Some(1)), props(&[boolean(AFTER_EFFECT, after_effect)]), clr])
}

/// One on-click effect of `class`/`preset` on shape `spid` whose behaviours are `behaviours`.
fn import_fx(class: i32, preset: i32, spid: u32, behaviours: Vec<Vec<u8>>) -> deckcraft_model::Presentation {
    let f = fx(CLICK, class, preset, spid);
    let tree = root(vec![main_sequence(vec![click(vec![(0, vec![effect_with(f, behaviours)])])])]);
    import_with(&[plain(spid)], Some(ppt10(&[tree])))
}

/// Spin 90 degrees clockwise: amount 90, option unchanged.
#[test]
fn spin_amount_degrees() {
    let p = import_fx(EMPHASIS, SPIN, 4101, vec![rotation(4101, 0x01, 90.0, 2000)]);
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!(a[0].effect, "spin");
    assert_eq!(a[0].amount, Some(90.0));
    assert_ne!(a[0].option, "counterClockwise");
    assert_eq!(a[0].duration_ms, 2000);
}

/// A negative spin is counter-clockwise, as in the pptx reader.
#[test]
fn spin_negative_is_counter_clockwise() {
    let p = import_fx(EMPHASIS, SPIN, 4102, vec![rotation(4102, 0x09, -720.0, 2000)]);
    let a = &p.slides[0].animations;
    assert_eq!(a[0].amount, Some(-720.0));
    assert_eq!(a[0].option, "counterClockwise");
}

/// Grow/Shrink to 150 %: amount 1.5 (fXBy / 100).
#[test]
fn grow_shrink_amount_scale() {
    let p = import_fx(EMPHASIS, GROW_SHRINK, 4103, vec![scale(4103, 0x01, 150.0, 150.0, 2000)]);
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!(a[0].effect, "growShrink");
    assert_eq!(a[0].amount, Some(1.5));
}

/// Unused "by" flags, NaN and truncated atoms give no amount and don't break the effect.
#[test]
fn unusable_amounts_are_ignored() {
    let short = container(EXT_TIME_NODE, 0, &[node_atom(BEHAVIOUR, Some(2000)), begin(0), container(ROTATION_CONTAINER, 0, &[atom(ROTATION, 0, &[1, 0, 0, 0, 0, 0, 0xB4, 0x42]), common(4104)])]);
    for b in [rotation(4104, 0x04, 90.0, 2000), rotation(4104, 0x01, f32::NAN, 2000), scale(4104, 0x02, 150.0, 150.0, 2000), short] {
        let p = import_fx(EMPHASIS, SPIN, 4104, vec![b]);
        let a = &p.slides[0].animations;
        assert_eq!(a.len(), 1, "{a:?}");
        assert_eq!(a[0].amount, None, "{a:?}");
    }
}

/// A rotation inside a sub-effect is not the effect's amount.
#[test]
fn sub_effect_rotation_is_not_an_amount() {
    let rot = container(ROTATION_CONTAINER, 0, &[atom(ROTATION, 0, &{
        let mut a = 1u32.to_le_bytes().to_vec();
        a.extend_from_slice(&[0u8; 16]);
        a[4..8].copy_from_slice(&45.0f32.to_le_bytes());
        a
    }), common(4105)]);
    let sub = container(SUB_EFFECT, 0, &[node_atom(BEHAVIOUR, Some(1)), props(&[boolean(AFTER_EFFECT, true)]), rot]);
    let p = import_fx(EMPHASIS, SPIN, 4105, vec![behaviour(4105, 0, Some(2000)), sub]);
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!(a[0].amount, None, "{a:?}");
}

/// "After animation: dim to RGB(128, 64, 255)" -> after = "8040FF"; no extra animation.
#[test]
fn dim_to_rgb_colour() {
    let f = fx(CLICK, ENTRANCE, 2, 4106);
    let behaviours = vec![set_visible(4106), behaviour(4106, 0, f.dur), dim(4106, true, true, 0, [128, 64, 255])];
    let tree = root(vec![main_sequence(vec![click(vec![(0, vec![effect_with(f, behaviours)])])])]);
    let p = import_with(&[plain(4106)], Some(ppt10(&[tree])));
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!(a[0].after.as_deref(), Some("8040FF"));
    assert_eq!((a[0].effect.as_str(), a[0].duration_ms), ("fly", 500), "sub-effects don't change the effect");
}

/// Not an after-effect, no "to" colour, a non-RGB model or out-of-range components: no dim.
#[test]
fn unusable_dims_are_ignored() {
    for sub in [dim(4107, false, true, 0, [1, 2, 3]), dim(4107, true, false, 0, [1, 2, 3]), dim(4107, true, true, 1, [1, 2, 3]), dim(4107, true, true, 0, [300, 0, 0])] {
        let f = fx(CLICK, ENTRANCE, 2, 4107);
        let behaviours = vec![set_visible(4107), behaviour(4107, 0, f.dur), sub];
        let tree = root(vec![main_sequence(vec![click(vec![(0, vec![effect_with(f, behaviours)])])])]);
        let p = import_with(&[plain(4107)], Some(ppt10(&[tree])));
        let a = &p.slides[0].animations;
        assert_eq!(a.len(), 1, "{a:?}");
        assert_eq!(a[0].after, None, "{a:?}");
    }
}
