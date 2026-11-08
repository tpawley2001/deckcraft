//! Builds that follow the master: a slide placeholder whose `AnimationInfoAtom.animBuildType` is
//! 0xFE ([MS-PPT] 2.13.4) plays the build of the matching placeholder on its main master
//! (slide title 0x0D -> master title 0x01, slide body 0x0E -> master body 0x02; 2.13.21).
//! Masters themselves play nothing.
#![allow(clippy::unwrap_used)]

use deckcraft_model::anim::{AnimStart, TextBuild};

use super::{MASTER_ID, anchor, drawing, fsp, master_with, slide_atom, streams_with_master, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};

const ANIMATION_INFO: u16 = 0x1014;
const ANIMATION_INFO_ATOM: u16 = 0x0FF1;
const FOLLOW_MASTER: u8 = 0xFE;

/// An `AnimationInfoAtom` (28 bytes): effect, direction, automatic delay (ms), order, build type.
fn info(effect: u8, dir: u8, auto_delay: Option<i32>, order: i16, build: u8) -> Vec<u8> {
    let mut a = vec![0u8; 28];
    if auto_delay.is_some() {
        a[4] = 0x04; // fAutomatic (bits 2-3 = 1)
    }
    a[12..16].copy_from_slice(&auto_delay.unwrap_or(0).to_le_bytes());
    a[16..18].copy_from_slice(&order.to_le_bytes());
    a[20] = build;
    a[21] = effect;
    a[22] = dir;
    container(ANIMATION_INFO, 0, &[atom(ANIMATION_INFO_ATOM, 0, &a)])
}

/// A placeholder shape of type `kind` (or a plain shape for `None`) with text and an optional build,
/// the PlaceholderAtom and AnimationInfo in one client data container as PowerPoint writes them.
fn shape(spid: u32, kind: Option<u8>, text_type: u32, text: &str, build: Option<Vec<u8>>) -> Vec<u8> {
    let mut data = vec![];
    if let Some(k) = kind {
        data.push(atom(rt::PLACEHOLDER_ATOM, 0, &[0, 0, 0, 0, k, 0, 0, 0]));
    }
    data.extend(build);
    let mut kids = vec![fsp(1, spid, 0xA00), anchor(100, 100, 4000, 1200)];
    if !data.is_empty() {
        kids.push(container(rt::CLIENT_DATA, 0, &data));
    }
    kids.push(text_box(text_type, text, &[]));
    container(rt::SP_CONTAINER, 0, &kids)
}

fn import(master_shapes: &[Vec<u8>], slide_shapes: &[Vec<u8>]) -> deckcraft_model::Presentation {
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, slide_shapes)]);
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, master_with(master_shapes), slide, &[]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// Wipe from the left (0x0A dir 2), after previous with 500 ms, as one object.
fn master_title_build() -> Vec<u8> {
    info(0x0A, 2, Some(500), 1, 1)
}

/// Box out (0x0B dir 0), on click, by first-level paragraph (build type 2).
fn master_body_build() -> Vec<u8> {
    info(0x0B, 0, None, 1, 2)
}

fn master_placeholders() -> Vec<Vec<u8>> {
    vec![
        shape(1030, Some(0x01), 0, "Click to edit Master title style", Some(master_title_build())),
        shape(1031, Some(0x02), 1, "Click to edit Master text styles", Some(master_body_build())),
    ]
}

/// Guard: the test effects are real mappings, not the `appear` fallback.
#[test]
fn the_test_effects_map_to_named_effects() {
    assert_eq!(crate::anim::effect(0x0A, 2), ("wipe", "l"));
    assert_eq!(crate::anim::effect(0x0B, 0), ("box", "out"));
}

#[test]
fn a_title_that_follows_the_master_plays_the_master_title_build() {
    let p = import(&master_placeholders(), &[shape(2050, Some(0x0D), 0, "Agenda", Some(info(0, 0, None, -1, FOLLOW_MASTER)))]);
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!(a[0].shape, p.slides[0].shapes[0].id);
    assert_eq!((a[0].effect.as_str(), a[0].option.as_str()), ("wipe", "l"));
    assert_eq!(a[0].start, AnimStart::AfterPrevious);
    assert_eq!(a[0].delay_ms, 500);
}

#[test]
fn a_body_that_follows_the_master_builds_by_paragraph() {
    let p = import(&master_placeholders(), &[shape(2051, Some(0x0E), 1, "One\rTwo\rThree", Some(info(0, 0, None, -1, FOLLOW_MASTER)))]);
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!((a[0].effect.as_str(), a[0].option.as_str()), ("box", "out"));
    assert_eq!(a[0].start, AnimStart::OnClick);
    assert_eq!(a[0].text_build, TextBuild::ByParagraph);
    assert_eq!(a[0].paragraph_build.as_ref().and_then(|b| b.build_level), Some(1));
}

/// Title and body both follow: two animations, in the slides' own order (body first here).
#[test]
fn the_slide_order_decides_the_sequence() {
    let p = import(
        &master_placeholders(),
        &[
            shape(2050, Some(0x0D), 0, "Agenda", Some(info(0, 0, None, 2, FOLLOW_MASTER))),
            shape(2051, Some(0x0E), 1, "One\rTwo", Some(info(0, 0, None, 1, FOLLOW_MASTER))),
        ],
    );
    let s = &p.slides[0];
    let effects: Vec<&str> = s.animations.iter().map(|a| a.effect.as_str()).collect();
    assert_eq!(effects, ["box", "wipe"]);
    assert_eq!(s.animations[0].shape, s.shapes[1].id);
    assert_eq!(s.animations[1].shape, s.shapes[0].id);
}

#[test]
fn nothing_to_follow_gives_no_animation() {
    // The master has placeholders without builds.
    let bare = [shape(1030, Some(0x01), 0, "Title", None), shape(1031, Some(0x02), 1, "Body", None)];
    let p = import(&bare, &[shape(2050, Some(0x0D), 0, "Agenda", Some(info(0, 0, None, -1, FOLLOW_MASTER)))]);
    assert!(p.slides[0].animations.is_empty(), "{:?}", p.slides[0].animations);
    // A plain (non-placeholder) shape that says "follow master" has nothing to follow either.
    let p = import(&master_placeholders(), &[shape(2052, None, 4, "Note", Some(info(0, 0, None, -1, FOLLOW_MASTER)))]);
    assert!(p.slides[0].animations.is_empty(), "{:?}", p.slides[0].animations);
}

/// Masters never animate, and a slide's own (non-follow) build is unchanged by the master's.
#[test]
fn own_builds_win_and_masters_do_not_animate() {
    let p = import(&master_placeholders(), &[shape(2050, Some(0x0D), 0, "Agenda", Some(info(0x06, 0, None, -1, 1)))]);
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].effect, "fade");
    assert_eq!(a[0].start, AnimStart::OnClick);
}
