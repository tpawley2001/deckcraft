//! Effects DeckCraft has no native playback for (the captured presets: Basic Zoom, Boomerang, Float,
//! Pinwheel…) play from the behaviours kept from their file (`Animation::kept`), as PowerPoint plays
//! an effect from its timing tree (ECMA-376 Part 1 §19.5: `p:set`, `p:animEffect`, `p:anim` with
//! `p:tavLst` keyframes and `fmla`). Effects with native playback keep it.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use deckcraft_anim::{AnimState, Timeline};
use deckcraft_model::anim::KeptBehaviours;
use deckcraft_model::{AnimClass, AnimStart, Animation, Shape, ShapeId, Slide, Xfrm};

const W: f64 = 960.0;
const H: f64 = 540.0;
const NS: &str =
    r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

fn set_visible() -> String {
    r#"<p:set><p:cBhvr><p:cTn id="6" dur="1" fill="hold"><p:stCondLst><p:cond delay="0"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="1"/></p:tgtEl><p:attrNameLst><p:attrName>style.visibility</p:attrName></p:attrNameLst></p:cBhvr><p:to><p:strVal val="visible"/></p:to></p:set>"#.into()
}

fn fade_in(id: u32) -> String {
    format!(
        r#"<p:animEffect transition="in" filter="fade"><p:cBhvr><p:cTn id="{id}" dur="1000"/><p:tgtEl><p:spTgt spid="1"/></p:tgtEl></p:cBhvr></p:animEffect>"#
    )
}

fn filter(id: u32, f: &str) -> String {
    format!(
        r#"<p:animEffect transition="in" filter="{f}"><p:cBhvr><p:cTn id="{id}" dur="1000"/><p:tgtEl><p:spTgt spid="1"/></p:tgtEl></p:cBhvr></p:animEffect>"#
    )
}

/// A linear `p:anim` on `attr` from `from` to `to`, `delay` ms after the effect starts, `dur` ms long.
fn anim(id: u32, attr: &str, from: &str, to: &str, delay: u32, dur: u32, fmla: Option<&str>) -> String {
    let fmla = fmla.map(|f| format!(r#" fmla="{f}""#)).unwrap_or_default();
    format!(
        r#"<p:anim calcmode="lin" valueType="num"><p:cBhvr additive="base"><p:cTn id="{id}" dur="{dur}" fill="hold"><p:stCondLst><p:cond delay="{delay}"/></p:stCondLst></p:cTn><p:tgtEl><p:spTgt spid="1"/></p:tgtEl><p:attrNameLst><p:attrName>{attr}</p:attrName></p:attrNameLst></p:cBhvr><p:tavLst><p:tav tm="0"{fmla}><p:val><p:strVal val="{from}"/></p:val></p:tav><p:tav tm="100000"{fmla}><p:val><p:strVal val="{to}"/></p:val></p:tav></p:tavLst></p:anim>"#
    )
}

/// State of the shape (100, 100, 200 x 100 pt) `t` seconds into a 1 s `effect` whose file kept
/// `behaviours` (the inside of the effect's `p:childTnLst`).
fn state(class: AnimClass, effect: &str, behaviours: &str, t: f64) -> AnimState {
    let shape = Shape { id: ShapeId(1), name: "S1".into(), xfrm: Some(Xfrm::new(100.0, 100.0, 200.0, 100.0)), ..Default::default() };
    let mut a = Animation { shape: ShapeId(1), class, effect: effect.into(), start: AnimStart::OnClick, duration_ms: 1000, ..Default::default() };
    let xml = format!("<p:childTnLst {NS}>{behaviours}</p:childTnLst>");
    a.kept = Some(KeptBehaviours { xml, read: Box::new(a.behaviour_settings()), paragraphs: vec![] });
    let slide = Slide { shapes: vec![shape], animations: vec![a], ..Default::default() };
    Timeline::new(&slide, W, H).state(ShapeId(1), None, 0, t)
}

fn close(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() < 1e-6, "{what}: got {a}, want {b}");
}

fn float_like() -> String {
    format!("{}{}{}", set_visible(), fade_in(7), anim(8, "ppt_y", "#ppt_y+0.1", "#ppt_y", 0, 1000, None))
}

#[test]
fn float_rises_and_fades_from_its_behaviours() {
    let s = state(AnimClass::Entrance, "floatBasic", &float_like(), 0.25);
    assert!(s.visible);
    close(s.opacity, 0.25, "fade in opacity");
    close(s.offset_y, 0.075 * H, "ppt_y 0.1 below, a quarter of the way up");
    close(s.offset_x, 0.0, "no horizontal motion");
}

#[test]
fn basic_zoom_scales_width_and_height_from_nothing() {
    let b = format!("{}{}{}", set_visible(), anim(7, "ppt_w", "0", "#ppt_w", 0, 1000, None), anim(8, "ppt_h", "0", "#ppt_h", 0, 1000, None));
    let s = state(AnimClass::Entrance, "basicZoom", &b, 0.25);
    close(s.scale_x, 0.25, "ppt_w scale");
    close(s.scale_y, 0.25, "ppt_h scale");
    close(s.opacity, 1.0, "no fade");
}

#[test]
fn rotation_keyframes_turn_the_shape() {
    let b = format!("{}{}", set_visible(), anim(7, "r", "#r-90", "#r", 0, 1000, None));
    let s = state(AnimClass::Entrance, "pinwheel", &b, 0.25);
    close(s.rotate, -67.5, "r from -90 to 0");
}

#[test]
fn wipe_filter_reveals_from_the_top() {
    let b = format!("{}{}", set_visible(), filter(7, "wipe(down)"));
    let s = state(AnimClass::Entrance, "wedge", &b, 0.25);
    let c = s.clip.expect("wipe(down) clips");
    for (i, want) in [0.0, 0.0, 1.0, 0.25].into_iter().enumerate() {
        close(c[i], want, &format!("clip[{i}]"));
    }
}

#[test]
fn a_behaviour_starts_at_its_own_delay() {
    let b = format!("{}{}", set_visible(), anim(7, "ppt_x", "#ppt_x-0.1", "#ppt_x", 500, 500, None));
    close(state(AnimClass::Entrance, "swish", &b, 0.25).offset_x, 0.0, "before its delay");
    close(state(AnimClass::Entrance, "swish", &b, 0.75).offset_x, -0.05 * W, "half way through its 500 ms");
}

#[test]
fn keyframe_formulas_use_the_dollar_value() {
    let b = format!("{}{}", set_visible(), anim(7, "ppt_x", "0", "1", 0, 1000, Some("#ppt_x+$*0.2")));
    close(state(AnimClass::Entrance, "boomerang", &b, 0.5).offset_x, 0.1 * W, "#ppt_x + 0.5 * 0.2");
}

#[test]
fn native_effects_keep_their_own_playback() {
    let b = format!("{}{}{}", set_visible(), fade_in(7), anim(8, "ppt_y", "#ppt_y+0.1", "#ppt_y", 0, 1000, None));
    let s = state(AnimClass::Entrance, "fade", &b, 0.25);
    close(s.offset_y, 0.0, "Fade plays natively, the kept ppt_y motion is not added");
}

#[test]
fn the_entrance_ends_at_the_shape_itself() {
    let s = state(AnimClass::Entrance, "floatBasic", &float_like(), 1.0);
    assert!(s.visible);
    close(s.opacity, 1.0, "end opacity");
    close(s.offset_x, 0.0, "end offset_x");
    close(s.offset_y, 0.0, "end offset_y");
    close(s.scale_x, 1.0, "end scale_x");
}
