//! Motion-path effects (`EffectType` 4) read from the PowerPoint 2002+ timing tree: the path is the
//! string `TimeVariant` (recInstance 1, varPath) of the behaviour's `TimeMotionBehaviorContainer`
//! (0xF12E, [MS-PPT] 2.8.41). Built on the timing-tree helpers of the parent test module.
#![allow(clippy::unwrap_used)]

use deckcraft_model::anim::{AnimClass, AnimStart};

use super::*;

const MOTION_BEHAVIOR_CONTAINER: u16 = 0xF12E;
const MOTION_BEHAVIOR: u16 = 0xF137;

/// A string `TimeVariant` (type 3) with recInstance `inst`, NUL-terminated as PowerPoint writes it.
fn string_variant(inst: u16, s: &str) -> Vec<u8> {
    let mut b = vec![3u8];
    for u in s.encode_utf16().chain([0]) {
        b.extend_from_slice(&u.to_le_bytes());
    }
    atom(VARIANT, inst, &b)
}

/// A behaviour node moving shape `spid` along `path` (any `TimeVariant` bytes).
fn motion_raw(spid: u32, delay: i32, dur: Option<i32>, path: Vec<u8>) -> Vec<u8> {
    let common = container(BEHAVIOR_CONTAINER, 0, &[atom(BEHAVIOR, 0, &[0; 16]), target(0, spid, (0, 0))]);
    // Flags and by/from/to as in a corpus deck; behaviorOrigin 2.
    let mut a = vec![0u8; 32];
    a[0..4].copy_from_slice(&0x98u32.to_le_bytes());
    a[28..32].copy_from_slice(&2u32.to_le_bytes());
    let motion = container(MOTION_BEHAVIOR_CONTAINER, 0, &[atom(MOTION_BEHAVIOR, 0, &a), path, common]);
    container(EXT_TIME_NODE, 0, &[node_atom(BEHAVIOUR, dur), begin(delay), motion])
}

fn motion(spid: u32, delay: i32, dur: Option<i32>, path: &str) -> Vec<u8> {
    motion_raw(spid, delay, dur, string_variant(1, path))
}

fn one_click(effects: Vec<Vec<u8>>) -> Vec<u8> {
    root(vec![main_sequence(vec![click(vec![(0, effects)])])])
}

/// A custom path and a preset path keep their class, effect, start, timing and path string.
#[test]
fn motion_paths_keep_their_path() {
    let custom = effect_with(fx(CLICK, MOTION, 0, 3101), vec![motion(3101, 0, Some(2000), "M 0 0  L 0.25 0  E")]);
    let curve = "M -2.77778E-6 -7.40741E-7 C -0.01806 0.06134 -0.06163 0.14699 -0.10868 0.17986 E";
    let wave = effect_with(Fx { delay: 500, ..fx(WITH, MOTION, 47, 3102) }, vec![motion(3102, 0, Some(1500), curve)]);
    let p = import_with(&[plain(3101), plain(3102)], Some(ppt10(&[one_click(vec![custom, wave])])));
    let s = &p.slides[0];
    let a = &s.animations;
    assert_eq!(a.len(), 2, "{a:?}");
    assert_eq!((a[0].shape, a[0].class, a[0].effect.as_str()), (s.shapes[0].id, AnimClass::Path, "customPath"));
    assert_eq!((a[0].start, a[0].delay_ms, a[0].duration_ms, a[0].preset_id), (AnimStart::OnClick, 0, 2000, Some(0)));
    assert_eq!(a[0].path.as_deref(), Some("M 0 0  L 0.25 0  E"));
    assert_eq!((a[1].shape, a[1].class, a[1].effect.as_str()), (s.shapes[1].id, AnimClass::Path, "pathWave"));
    assert_eq!((a[1].start, a[1].delay_ms, a[1].duration_ms, a[1].preset_id), (AnimStart::WithPrevious, 500, 1500, Some(47)));
    assert_eq!(a[1].path.as_deref(), Some(curve));
}

/// A motion effect whose path is not a string, or is absurdly long, is skipped; the others stay.
#[test]
fn bad_paths_are_skipped() {
    let mut int_path = vec![1u8];
    int_path.extend_from_slice(&5i32.to_le_bytes());
    let not_string = effect_with(fx(CLICK, MOTION, 0, 3111), vec![motion_raw(3111, 0, Some(500), atom(VARIANT, 1, &int_path))]);
    let long = format!("M 0 0 {}E", "L 0.1 0.1 ".repeat(7000));
    let too_long = effect_with(fx(WITH, MOTION, 0, 3111), vec![motion(3111, 0, Some(500), &long)]);
    let fine = effect_with(fx(WITH, ENTRANCE, 10, 3111), vec![behaviour(3111, 0, Some(500))]);
    let p = import_with(&[plain(3111)], Some(ppt10(&[one_click(vec![not_string, too_long, fine])])));
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!((a[0].class, a[0].effect.as_str()), (AnimClass::Entrance, "fade"));
}

/// Saved as .pptx and reopened, the motion path keeps its class and path string.
#[test]
fn motion_paths_survive_a_pptx_round_trip() {
    let custom = effect_with(fx(CLICK, MOTION, 0, 3121), vec![motion(3121, 0, Some(2000), "M 0 0 L 0.25 0.1 E")]);
    let p = import_with(&[plain(3121)], Some(ppt10(&[one_click(vec![custom])])));
    let bytes = deckcraft_engine::cmd::file::save_bytes(&p, "pptx").unwrap();
    let back = deckcraft_engine::cmd::file::open_presentation("Motion.pptx", &bytes).unwrap();
    let a = &back.slides[0].animations;
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!(a[0].class, AnimClass::Path);
    assert_eq!(a[0].path.as_deref(), Some("M 0 0 L 0.25 0.1 E"));
}
