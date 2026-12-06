//! Colour-change emphasis effects (Fill Color, Line Color, Font Color, Color Pulse) keep the colour
//! they change to: the `colorTo` of the effect's `TimeColorBehaviorAtom` (0xF135, [MS-PPT] 2.8.53)
//! in the PowerPoint 2002+ timing tree, RGB or a colour-scheme index resolved against the slide's
//! scheme. Child module of `tests_pp10`: reuses its record builders.
#![allow(clippy::unwrap_used)]

use super::*;
use deckcraft_model::{ColorRef, Rgba, SchemeSlot};

const COLOR_CONTAINER: u16 = 0xF12C;
const COLOR: u16 = 0xF135;
const SUB_EFFECT: u16 = 0xF145;

/// Emphasis presets: Change Fill Color 1, Change Font Color 3, Change Line Color 7, Color Pulse 27.
const FILL_COLOR: i32 = 1;
const FONT_COLOR: i32 = 3;
const LINE_COLOR: i32 = 7;
const COLOR_PULSE: i32 = 27;

/// A colour behaviour on `spid` whose `colorTo` is `(model, c0, c1, c2)`, with flag word `flags`.
fn color_behaviour(spid: u32, flags: u32, model: u32, c: [i32; 3]) -> Vec<u8> {
    let mut a = Vec::new();
    a.extend_from_slice(&flags.to_le_bytes());
    a.extend_from_slice(&0u32.to_le_bytes()); // colorSpace
    a.extend_from_slice(&0u32.to_le_bytes()); // colorDirection
    a.extend_from_slice(&[0u8; 16]); // colorBy
    a.extend_from_slice(&[0u8; 16]); // colorFrom
    a.extend_from_slice(&model.to_le_bytes());
    for v in c {
        a.extend_from_slice(&v.to_le_bytes());
    }
    assert_eq!(a.len(), 60);
    let common = container(BEHAVIOR_CONTAINER, 0, &[atom(BEHAVIOR, 0, &[0; 16]), target(0, spid, (0, 0))]);
    container(COLOR_CONTAINER, 0, &[atom(COLOR, 0, &a), common])
}

/// The behaviour time node holding one colour behaviour.
fn color_node(spid: u32, flags: u32, model: u32, c: [i32; 3]) -> Vec<u8> {
    container(EXT_TIME_NODE, 0, &[node_atom(BEHAVIOUR, Some(2000)), begin(0), color_behaviour(spid, flags, model, c)])
}

/// One on-click emphasis of `preset` on shape `spid` whose behaviours are `behaviours`.
fn import_emphasis(preset: i32, spid: u32, behaviours: Vec<Vec<u8>>) -> deckcraft_model::Presentation {
    let f = fx(CLICK, EMPHASIS, preset, spid);
    let tree = root(vec![main_sequence(vec![click(vec![(0, vec![effect_with(f, behaviours)])])])]);
    import_with(&[plain(spid)], Some(ppt10(&[tree])))
}

fn rgb(r: u8, g: u8, b: u8) -> Option<ColorRef> {
    Some(ColorRef::rgb(Rgba::rgb(r, g, b)))
}

/// RGB "to" colours, one per colour effect: the effect's colour, effect and timing unchanged.
#[test]
fn rgb_to_colour_is_the_effect_colour() {
    for (preset, effect, c) in [
        (FILL_COLOR, "fillColor", [255, 0, 0]),
        (FONT_COLOR, "fontColor", [0, 128, 255]),
        (LINE_COLOR, "lineColor", [18, 52, 86]),
        (COLOR_PULSE, "colorPulse", [255, 255, 0]),
    ] {
        let p = import_emphasis(preset, 4201, vec![color_node(4201, 0x04, 0, c)]);
        let a = &p.slides[0].animations;
        assert_eq!(a.len(), 1, "{a:?}");
        assert_eq!(a[0].effect, effect);
        assert_eq!(a[0].color, rgb(c[0] as u8, c[1] as u8, c[2] as u8), "{effect}");
        assert_eq!((a[0].amount, a[0].after.as_deref()), (None, None), "{effect}");
    }
}

/// A colour-scheme index (model 2) is the slide's scheme colour at that index, as RGB. The test deck's
/// master scheme puts (0, 0xCC, 0) at index 4 (the theme's accent 1).
#[test]
fn scheme_index_resolves_to_the_slide_scheme() {
    let p = import_emphasis(FILL_COLOR, 4202, vec![color_node(4202, 0x04, 2, [4, 0, 0])]);
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1, "{a:?}");
    let accent = p.masters[0].theme.colors.get(SchemeSlot::Accent1);
    assert_eq!(accent, Rgba::rgb(0, 0xCC, 0));
    assert_eq!(a[0].color, Some(ColorRef::rgb(accent)));
}

/// No "to" flag, HSL or unknown models, out-of-range components or index: no colour, effect kept.
#[test]
fn unusable_colours_are_ignored() {
    for (flags, model, c) in [(0x01, 0, [255, 0, 0]), (0x02, 0, [255, 0, 0]), (0x04, 1, [10, 20, 30]), (0x04, 7, [1, 2, 3]), (0x04, 0, [256, 0, 0]), (0x04, 0, [-1, 0, 0]), (0x04, 2, [8, 0, 0])] {
        let p = import_emphasis(FILL_COLOR, 4203, vec![color_node(4203, flags, model, c)]);
        let a = &p.slides[0].animations;
        assert_eq!(a.len(), 1, "{a:?}");
        assert_eq!(a[0].effect, "fillColor");
        assert_eq!(a[0].color, None, "flags {flags:#x} model {model} {c:?}");
    }
}

/// The first usable colour wins: an unusable one before it is skipped.
#[test]
fn first_usable_colour_wins() {
    let p = import_emphasis(FONT_COLOR, 4204, vec![color_node(4204, 0x00, 0, [1, 2, 3]), color_node(4204, 0x04, 0, [10, 20, 30]), color_node(4204, 0x04, 0, [40, 50, 60])]);
    assert_eq!(p.slides[0].animations[0].color, rgb(10, 20, 30));
}

/// A colour inside a sub-effect ("dim after animation") is not the effect's colour; it stays the dim.
#[test]
fn sub_effect_colour_is_not_the_effect_colour() {
    let sub = container(SUB_EFFECT, 0, &[node_atom(BEHAVIOUR, Some(1)), props(&[boolean(AFTER_EFFECT, true)]), color_behaviour(4205, 0x04, 0, [128, 64, 255])]);
    let p = import_emphasis(FILL_COLOR, 4205, vec![behaviour(4205, 0, Some(2000)), sub]);
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!(a[0].color, None, "{a:?}");
    assert_eq!(a[0].after.as_deref(), Some("8040FF"));
}
