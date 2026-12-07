//! Custom animation read from the PowerPoint 2002+ timing tree: the `ExtTimeNodeContainer`
//! (0xF144, [MS-PPT] 2.8.15) in a slide's `___PPT10` programmable binary tag. Decks are built
//! from records here; the shapes and `AnimationInfoAtom` builds come from the parent module.
#![allow(clippy::unwrap_used)]

use deckcraft_model::anim::{AnimClass, AnimStart};

use super::super::{MASTER_ID, anchor, drawing, fsp, slide_atom, streams_with_slide, text_box, utf16};
use super::{one, shape};
use crate::doc::rt;
use crate::record::build::{atom, container};

const PROG_TAGS: u16 = 0x1388;
const PROG_BINARY_TAG: u16 = 0x138A;
const BINARY_TAG_DATA_BLOB: u16 = 0x138B;
const EXT_TIME_NODE: u16 = 0xF144;
const TIME_NODE: u16 = 0xF127;
const PROPERTY_LIST: u16 = 0xF13D;
const VARIANT: u16 = 0xF142;
const CONDITION_CONTAINER: u16 = 0xF125;
const CONDITION: u16 = 0xF128;
const EFFECT_BEHAVIOR_CONTAINER: u16 = 0xF12D;
const EFFECT_BEHAVIOR: u16 = 0xF136;
const SET_BEHAVIOR_CONTAINER: u16 = 0xF131;
const SET_BEHAVIOR: u16 = 0xF13A;
const BEHAVIOR_CONTAINER: u16 = 0xF12A;
const BEHAVIOR: u16 = 0xF133;
const VISUAL_ELEMENT: u16 = 0xF13C;
const VISUAL_SHAPE: u16 = 0x2AFB;
const VISUAL_PAGE: u16 = 0x2B01;

// TimeNodeTypeEnum
const PARALLEL: u32 = 0;
const SEQUENTIAL: u32 = 1;
const BEHAVIOUR: u32 = 3;
// TimePropertyID4TimeNode
const EFFECT_ID: u16 = 0x09;
const EFFECT_DIR: u16 = 0x0A;
const EFFECT_TYPE: u16 = 0x0B;
const AFTER_EFFECT: u16 = 0x0D;
const GROUP_ID: u16 = 0x13;
const EFFECT_NODE_TYPE: u16 = 0x14;
// ConditionEnum
const BEGIN: u16 = 2;
const NEXT: u16 = 4;
// EffectNodeType
const CLICK: i32 = 1;
const WITH: i32 = 2;
const AFTER: i32 = 3;
const MAIN_SEQUENCE: i32 = 4;
const INTERACTIVE_SEQUENCE: i32 = 5;
const TIMING_ROOT: i32 = 9;
// EffectType
const ENTRANCE: i32 = 1;
const EXIT: i32 = 2;
const EMPHASIS: i32 = 3;
const MOTION: i32 = 4;

/// `TimeNodeAtom`: node type, and a duration when `dur` is set (fDurationProperty).
fn node_atom(kind: u32, dur: Option<i32>) -> Vec<u8> {
    let mut a = vec![0u8; 32];
    a[8..12].copy_from_slice(&kind.to_le_bytes());
    a[24..28].copy_from_slice(&dur.unwrap_or(0).to_le_bytes());
    let flags: u32 = 0x08 | if dur.is_some() { 0x10 } else { 0 };
    a[28..32].copy_from_slice(&flags.to_le_bytes());
    atom(TIME_NODE, 0, &a)
}

fn int(id: u16, v: i32) -> Vec<u8> {
    let mut b = vec![1u8];
    b.extend_from_slice(&v.to_le_bytes());
    atom(VARIANT, id, &b)
}

fn boolean(id: u16, v: bool) -> Vec<u8> {
    atom(VARIANT, id, &[0, u8::from(v)])
}

fn props(vars: &[Vec<u8>]) -> Vec<u8> {
    container(PROPERTY_LIST, 0, vars)
}

/// A `VisualShapeAtom` target: element type, spid, character range.
fn target(kind: u32, spid: u32, range: (i32, i32)) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [kind, 1, spid] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&range.0.to_le_bytes());
    b.extend_from_slice(&range.1.to_le_bytes());
    container(VISUAL_ELEMENT, 0, &[atom(VISUAL_SHAPE, 0, &b)])
}

/// A `TimeConditionContainer` of kind `instance`.
fn cond(instance: u16, object: u32, event: u32, id: u32, delay: i32, element: Option<Vec<u8>>) -> Vec<u8> {
    let mut a = Vec::new();
    for v in [object, event, id] {
        a.extend_from_slice(&v.to_le_bytes());
    }
    a.extend_from_slice(&delay.to_le_bytes());
    let mut kids = vec![atom(CONDITION, 0, &a)];
    kids.extend(element);
    container(CONDITION_CONTAINER, instance, &kids)
}

fn begin(delay: i32) -> Vec<u8> {
    cond(BEGIN, 0, 0, 0, delay, None)
}

/// A behaviour node (an effect/filter behaviour) animating the whole of shape `spid`.
fn behaviour(spid: u32, delay: i32, dur: Option<i32>) -> Vec<u8> {
    behaviour_on(target(0, spid, (0, 0)), delay, dur)
}

fn behaviour_on(element: Vec<u8>, delay: i32, dur: Option<i32>) -> Vec<u8> {
    let common = container(BEHAVIOR_CONTAINER, 0, &[atom(BEHAVIOR, 0, &[0; 16]), element]);
    let effect = container(EFFECT_BEHAVIOR_CONTAINER, 0, &[atom(EFFECT_BEHAVIOR, 0, &[0; 8]), common]);
    container(EXT_TIME_NODE, 0, &[node_atom(BEHAVIOUR, dur), begin(delay), effect])
}

/// The 1 ms "set visibility" behaviour PowerPoint puts in every entrance.
fn set_visible(spid: u32) -> Vec<u8> {
    let common = container(BEHAVIOR_CONTAINER, 0, &[atom(BEHAVIOR, 0, &[0; 16]), target(0, spid, (0, 0))]);
    let set = container(SET_BEHAVIOR_CONTAINER, 0, &[atom(SET_BEHAVIOR, 0, &[0; 8]), common]);
    container(EXT_TIME_NODE, 0, &[node_atom(BEHAVIOUR, Some(1)), begin(0), set])
}

/// One effect.
#[derive(Clone, Copy)]
struct Fx {
    node: i32,
    class: i32,
    preset: i32,
    subtype: Option<i32>,
    delay: i32,
    spid: u32,
    dur: Option<i32>,
}

const fn fx(node: i32, class: i32, preset: i32, spid: u32) -> Fx {
    Fx { node, class, preset, subtype: None, delay: 0, spid, dur: Some(500) }
}

fn effect_with(f: Fx, behaviours: Vec<Vec<u8>>) -> Vec<u8> {
    let mut vars = vec![int(EFFECT_NODE_TYPE, f.node), int(EFFECT_TYPE, f.class), int(EFFECT_ID, f.preset), int(GROUP_ID, 1)];
    if let Some(s) = f.subtype {
        vars.push(int(EFFECT_DIR, s));
    }
    let mut kids = vec![node_atom(PARALLEL, None), props(&vars), begin(f.delay)];
    kids.extend(behaviours);
    container(EXT_TIME_NODE, 0, &kids)
}

fn effect(f: Fx) -> Vec<u8> {
    effect_with(f, vec![set_visible(f.spid), behaviour(f.spid, 0, f.dur)])
}

/// A parallel group starting `delay` ms after its parent (-1 = waits for a click).
fn group(delay: i32, children: Vec<Vec<u8>>) -> Vec<u8> {
    let mut kids = vec![node_atom(PARALLEL, None), begin(delay)];
    kids.extend(children);
    container(EXT_TIME_NODE, 0, &kids)
}

/// One click: inner groups at their offsets.
fn click(inner: Vec<(i32, Vec<Vec<u8>>)>) -> Vec<u8> {
    group(-1, inner.into_iter().map(|(d, e)| group(d, e)).collect())
}

fn main_sequence(clicks: Vec<Vec<u8>>) -> Vec<u8> {
    let page = container(VISUAL_ELEMENT, 0, &[atom(VISUAL_PAGE, 0, &0u32.to_le_bytes())]);
    let mut kids = vec![node_atom(SEQUENTIAL, None), props(&[int(EFFECT_NODE_TYPE, MAIN_SEQUENCE)]), cond(NEXT, 1, 9, 0, 0, Some(page))];
    kids.extend(clicks);
    container(EXT_TIME_NODE, 0, &kids)
}

fn root(sequences: Vec<Vec<u8>>) -> Vec<u8> {
    let mut kids = vec![node_atom(PARALLEL, Some(-1)), props(&[int(EFFECT_NODE_TYPE, TIMING_ROOT)])];
    kids.extend(sequences);
    container(EXT_TIME_NODE, 0, &kids)
}

/// The slide's `ProgTags` with a `___PPT10` tag whose blob holds `records`.
fn ppt10(records: &[Vec<u8>]) -> Vec<u8> {
    let name = atom(rt::CSTRING, 0, &utf16("___PPT10"));
    container(PROG_TAGS, 0, &[container(PROG_BINARY_TAG, 0, &[name, atom(BINARY_TAG_DATA_BLOB, 0, &records.concat())])])
}

fn import_with(shapes: &[Vec<u8>], tags: Option<Vec<u8>>) -> deckcraft_model::Presentation {
    let mut kids = vec![slide_atom(1, MASTER_ID, 0x7), drawing(None, shapes)];
    kids.extend(tags);
    let slide = container(rt::SLIDE, 0, &kids);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn plain(spid: u32) -> Vec<u8> {
    shape(spid, "x", None)
}

/// Guard: a `___PPT10` tag without a timing tree keeps the `AnimationInfoAtom` builds.
#[test]
fn a_tag_without_a_timing_tree_keeps_the_builds() {
    let other = atom(0x2EEB, 0, &[0; 8]); // SlideTime10Atom
    let p = import_with(&[shape(3001, "A", Some(one(0x0C, 0, 1)))], Some(ppt10(&[other])));
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!((a[0].effect.as_str(), a[0].option.as_str()), ("fly", "l"));
}

/// On click / with previous / after previous, each effect's own delay (not its group's offset),
/// classes, presets, subtypes and durations, in tree order across two clicks.
#[test]
fn effects_keep_their_start_delay_order_and_preset() {
    let tree = root(vec![main_sequence(vec![
        click(vec![
            (0, vec![effect(Fx { subtype: Some(8), dur: Some(700), ..fx(CLICK, ENTRANCE, 2, 3011) }), effect(fx(WITH, ENTRANCE, 10, 3012))]),
            (700, vec![effect(Fx { subtype: Some(1), delay: 250, ..fx(AFTER, ENTRANCE, 22, 3013) })]),
        ]),
        click(vec![(0, vec![effect(Fx { subtype: Some(4), dur: Some(800), ..fx(CLICK, EXIT, 2, 3011) })])]),
    ])]);
    let p = import_with(&[plain(3011), plain(3012), plain(3013)], Some(ppt10(&[tree])));
    let s = &p.slides[0];
    let a = &s.animations;
    assert_eq!(a.len(), 4, "{a:?}");
    let ids = [s.shapes[0].id, s.shapes[1].id, s.shapes[2].id, s.shapes[0].id];
    let want = [
        (AnimClass::Entrance, "fly", "l", AnimStart::OnClick, 0, 700, 2, Some(8)),
        (AnimClass::Entrance, "fade", "", AnimStart::WithPrevious, 0, 500, 10, None),
        (AnimClass::Entrance, "wipe", "t", AnimStart::AfterPrevious, 250, 500, 22, Some(1)),
        (AnimClass::Exit, "flyOut", "b", AnimStart::OnClick, 0, 800, 2, Some(4)),
    ];
    for (i, (class, effect, option, start, delay, dur, preset, sub)) in want.into_iter().enumerate() {
        let x = &a[i];
        assert_eq!(x.shape, ids[i], "#{i}");
        assert_eq!((x.class, x.effect.as_str(), x.option.as_str()), (class, effect, option), "#{i}");
        assert_eq!((x.start, x.delay_ms, x.duration_ms), (start, delay, dur), "#{i}");
        assert_eq!((x.preset_id, x.preset_subtype), (Some(preset), sub), "#{i}");
    }
}

/// The tree replaces the down-level `AnimationInfoAtom` builds; the two are never both kept.
#[test]
fn the_tree_supersedes_the_builds() {
    let tree = root(vec![main_sequence(vec![click(vec![(0, vec![effect(fx(CLICK, ENTRANCE, 53, 3021))])])])]);
    let p = import_with(&[shape(3021, "A", Some(one(0x0C, 0, 1))), shape(3022, "B", Some(one(0x06, 0, 2)))], Some(ppt10(&[tree])));
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!((a[0].shape, a[0].effect.as_str()), (p.slides[0].shapes[0].id, "zoom"));
}

/// Emphasis presets, an unknown entrance preset (falls back to Fade, keeps its id), Appear and
/// Disappear (only 1 ms set behaviours: duration 0).
#[test]
fn emphasis_and_unknown_presets() {
    let only_set = |f: Fx| effect_with(f, vec![set_visible(f.spid)]);
    let tree = root(vec![main_sequence(vec![click(vec![(
        0,
        vec![
            effect(Fx { dur: Some(2000), ..fx(CLICK, EMPHASIS, 8, 3031) }),
            effect(Fx { dur: Some(2000), ..fx(WITH, EMPHASIS, 6, 3031) }),
            effect(fx(WITH, EMPHASIS, 26, 3031)),
            effect(Fx { dur: Some(2000), ..fx(WITH, EMPHASIS, 1, 3031) }),
            effect(fx(WITH, ENTRANCE, 999, 3031)),
            only_set(fx(WITH, ENTRANCE, 1, 3031)),
            only_set(fx(WITH, EXIT, 1, 3031)),
        ],
    )])])]);
    let p = import_with(&[plain(3031)], Some(ppt10(&[tree])));
    let got: Vec<_> = p.slides[0].animations.iter().map(|a| (a.class, a.effect.as_str(), a.preset_id, a.duration_ms)).collect();
    assert_eq!(
        got,
        [
            (AnimClass::Emphasis, "spin", Some(8), 2000),
            (AnimClass::Emphasis, "growShrink", Some(6), 2000),
            (AnimClass::Emphasis, "pulse", Some(26), 500),
            (AnimClass::Emphasis, "fillColor", Some(1), 2000),
            (AnimClass::Entrance, "fade", Some(999), 500),
            (AnimClass::Entrance, "appear", Some(1), 0),
            (AnimClass::Exit, "disappear", Some(1), 0),
        ]
    );
}

/// Duration: the latest end of the effect's timed behaviours (begin delay + duration); an effect
/// with no timed behaviour takes the effect's default.
#[test]
fn duration_is_the_latest_behaviour_end() {
    let f = fx(CLICK, ENTRANCE, 10, 3041);
    let staggered = effect_with(f, vec![set_visible(3041), behaviour(3041, 0, Some(400)), behaviour(3041, 300, Some(900))]);
    let g = Fx { node: AFTER, spid: 3042, ..f };
    let untimed = effect_with(g, vec![set_visible(3042), behaviour(3042, 0, None)]);
    let tree = root(vec![main_sequence(vec![click(vec![(0, vec![staggered]), (1200, vec![untimed])])])]);
    let p = import_with(&[plain(3041), plain(3042)], Some(ppt10(&[tree])));
    let d: Vec<_> = p.slides[0].animations.iter().map(|a| a.duration_ms).collect();
    assert_eq!(d, [1200, 500]);
}

/// Motion paths (part 2), after-effect nodes and effects on unknown shapes are skipped; a tree
/// left with nothing falls back to the builds.
#[test]
fn skipped_nodes_and_fallback() {
    let after_node = {
        let vars = [int(EFFECT_NODE_TYPE, WITH), int(EFFECT_TYPE, ENTRANCE), int(EFFECT_ID, 10), boolean(AFTER_EFFECT, true)];
        container(EXT_TIME_NODE, 0, &[node_atom(PARALLEL, None), props(&vars), begin(0), behaviour(3051, 0, Some(500))])
    };
    let tree =
        root(vec![main_sequence(vec![click(vec![(0, vec![effect(fx(CLICK, MOTION, 0, 3051)), after_node, effect(fx(WITH, ENTRANCE, 10, 9999))])])])]);
    let p = import_with(&[shape(3051, "A", Some(one(0x0A, 3, 1)))], Some(ppt10(&[tree])));
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!((a[0].effect.as_str(), a[0].option.as_str()), ("wipe", "t"), "fell back to the build");

    let with_one = root(vec![main_sequence(vec![click(vec![(
        0,
        vec![effect(fx(CLICK, MOTION, 0, 3051)), effect(Fx { node: WITH, ..fx(CLICK, ENTRANCE, 10, 3051) })],
    )])])]);
    let p = import_with(&[shape(3051, "A", Some(one(0x0A, 3, 1)))], Some(ppt10(&[with_one])));
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!((a[0].effect.as_str(), a[0].start), ("fade", AnimStart::WithPrevious));
}

/// A text-range target animates the paragraph holding its first character.
#[test]
fn a_text_range_target_animates_one_paragraph() {
    let range = |start: i32, end: i32, f: Fx| effect_with(f, vec![behaviour_on(target(2, 3061, (start, end)), 0, Some(500))]);
    let tree = root(vec![main_sequence(vec![click(vec![(
        0,
        vec![range(0, 3, fx(CLICK, ENTRANCE, 10, 3061)), range(4, 7, fx(AFTER, ENTRANCE, 10, 3061)), range(8, 13, fx(AFTER, ENTRANCE, 10, 3061))],
    )])])]);
    let p = import_with(&[shape(3061, "One\rTwo\rThree", None)], Some(ppt10(&[tree])));
    let paras: Vec<_> = p.slides[0].animations.iter().map(|a| a.paragraph).collect();
    assert_eq!(paras, [Some(0), Some(1), Some(2)]);
}

/// Effects in an interactive sequence play when their trigger shape is clicked.
#[test]
fn interactive_sequences_keep_their_trigger() {
    let trigger = cond(BEGIN, 1, 5, 0, 0, Some(target(0, 3071, (0, 0))));
    let interactive = container(
        EXT_TIME_NODE,
        0,
        &[
            node_atom(SEQUENTIAL, None),
            props(&[int(EFFECT_NODE_TYPE, INTERACTIVE_SEQUENCE)]),
            trigger,
            click(vec![(0, vec![effect(fx(CLICK, ENTRANCE, 10, 3072))])]),
        ],
    );
    let tree = root(vec![main_sequence(vec![click(vec![(0, vec![effect(fx(CLICK, ENTRANCE, 1, 3071))])])]), interactive]);
    let p = import_with(&[plain(3071), plain(3072)], Some(ppt10(&[tree])));
    let s = &p.slides[0];
    let a = &s.animations;
    assert_eq!(a.len(), 2, "{a:?}");
    assert_eq!((a[0].shape, a[0].trigger), (s.shapes[0].id, None));
    assert_eq!((a[1].shape, a[1].effect.as_str(), a[1].trigger), (s.shapes[1].id, "fade", Some(s.shapes[0].id)));
}

/// An effect on a shape inside a group animates that shape.
#[test]
fn a_grouped_shape_is_a_target() {
    let grouped = container(
        rt::SPGR_CONTAINER,
        0,
        &[container(rt::SP_CONTAINER, 0, &[atom(rt::FSPGR, 1, &[0; 16]), fsp(0, 3080, 0x201), anchor(100, 100, 400, 400)]), plain(3081)],
    );
    let tree = root(vec![main_sequence(vec![click(vec![(0, vec![effect(fx(CLICK, ENTRANCE, 10, 3081))])])])]);
    let p = import_with(&[grouped], Some(ppt10(&[tree])));
    let s = &p.slides[0];
    assert_eq!(s.animations.len(), 1, "{:?}", s.animations);
    assert_eq!(s.animations[0].shape, s.shapes[0].children()[0].id);
}

/// Short atoms, deep nesting and huge values never panic.
#[test]
fn hostile_trees_never_panic() {
    let mut deep = effect(fx(CLICK, ENTRANCE, 10, 3091));
    for _ in 0..300 {
        deep = container(EXT_TIME_NODE, 0, &[node_atom(PARALLEL, None), deep]);
    }
    let short = container(
        EXT_TIME_NODE,
        0,
        &[
            atom(TIME_NODE, 0, &[1, 2, 3]),
            container(PROPERTY_LIST, 0, &[atom(VARIANT, EFFECT_NODE_TYPE, &[1]), atom(VARIANT, EFFECT_TYPE, &[])]),
            atom(CONDITION, 0, &[0xFF; 5]),
            container(VISUAL_ELEMENT, 0, &[atom(VISUAL_SHAPE, 0, &[0xFF; 7])]),
        ],
    );
    let huge = effect(Fx { delay: i32::MIN, dur: Some(i32::MAX), subtype: Some(i32::MIN), ..fx(CLICK, ENTRANCE, i32::MAX, 3091) });
    for tree in [deep, short, root(vec![main_sequence(vec![click(vec![(i32::MAX, vec![huge])])])])] {
        let _ = import_with(&[plain(3091), text_box(4, "t", &[])], Some(ppt10(&[tree])));
    }
}

// Kept exactly as written (one long `for` line), so rustfmt leaves it alone.
#[rustfmt::skip]
#[path = "tests_pp10_after.rs"]
mod after;
#[path = "tests_pp10_motion.rs"]
mod motion;
/// Emphasis amounts and "dim to colour" after animation.
#[rustfmt::skip]
#[path = "tests_pp10_amounts.rs"]
mod amounts;
/// Colour-change emphasis colours.
#[rustfmt::skip]
#[path = "tests_pp10_emphasis_color.rs"]
mod emphasis_color;
#[path = "tests_pp10_dim_scheme.rs"]
mod dim_scheme;
/// Media commands (Play, Pause, Stop).
#[path = "tests_pp10_media.rs"]
mod media;
