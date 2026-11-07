//! Build animations read from each shape's `AnimationInfoContainer` (0x1014) / `AnimationInfoAtom`
//! (0x0FF1, [MS-PPT]). The deck is `super::streams_with_slide` around a slide built here.
#![allow(clippy::unwrap_used)]

use deckcraft_model::anim::{AnimClass, AnimStart, TextBuild};

use super::{MASTER_ID, anchor, drawing, fsp, slide_atom, streams_with_slide, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};

const ANIMATION_INFO: u16 = 0x1014;
const ANIMATION_INFO_ATOM: u16 = 0x0FF1;

/// One build: effect, direction, automatic (with delay ms), order, build type.
#[derive(Clone, Copy)]
struct Build {
    effect: u8,
    dir: u8,
    auto_delay: Option<i32>,
    order: i16,
    build: u8,
}

fn info(b: Build) -> Vec<u8> {
    let mut a = vec![0u8; 28];
    if b.auto_delay.is_some() {
        a[4] = 0x04; // fAutomatic = 1 (bits 2-3)
    }
    a[12..16].copy_from_slice(&b.auto_delay.unwrap_or(0).to_le_bytes());
    a[16..18].copy_from_slice(&b.order.to_le_bytes());
    a[20] = b.build;
    a[21] = b.effect;
    a[22] = b.dir;
    container(ANIMATION_INFO, 0, &[atom(ANIMATION_INFO_ATOM, 0, &a)])
}

/// A rectangle with text and, optionally, a build.
fn shape(spid: u32, text: &str, build: Option<Build>) -> Vec<u8> {
    let mut kids = vec![fsp(1, spid, 0xA00), anchor(100, 100, 400, 400)];
    if let Some(b) = build {
        kids.push(container(rt::CLIENT_DATA, 0, &[info(b)]));
    }
    kids.push(text_box(4, text, &[]));
    container(rt::SP_CONTAINER, 0, &kids)
}

fn import(shapes: &[Vec<u8>]) -> deckcraft_model::Presentation {
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, shapes)]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

const fn one(effect: u8, dir: u8, order: i16) -> Build {
    Build { effect, dir, auto_delay: None, order, build: 1 }
}

/// Guard: shapes without AnimationInfo give a slide without animations.
#[test]
fn shapes_without_builds_have_no_animations() {
    let p = import(&[shape(2070, "Plain", None)]);
    assert!(p.slides[0].animations.is_empty());
}

#[test]
fn builds_keep_start_delay_and_order() {
    let p = import(&[
        shape(2070, "Fly", Some(one(0x0C, 0, 2))),
        shape(2071, "Wipe", Some(Build { effect: 0x0A, dir: 3, auto_delay: Some(1500), order: 1, build: 1 })),
        shape(2072, "None", None),
        shape(2073, "NoBuild", Some(Build { build: 0, ..one(0x06, 0, 3) })),
    ]);
    let s = &p.slides[0];
    let a = &s.animations;
    assert_eq!(a.len(), 2, "{a:?}");
    // orderID 1 plays first.
    assert_eq!(a[0].shape, s.shapes[1].id);
    assert_eq!((a[0].effect.as_str(), a[0].option.as_str()), ("wipe", "t"));
    assert_eq!((a[0].start, a[0].delay_ms), (AnimStart::AfterPrevious, 1500));
    assert_eq!(a[1].shape, s.shapes[0].id);
    assert_eq!((a[1].effect.as_str(), a[1].option.as_str()), ("fly", "l"));
    assert_eq!((a[1].start, a[1].delay_ms), (AnimStart::OnClick, 0));
    assert_eq!(a[1].class, AnimClass::Entrance);
    assert_eq!(a[1].duration_ms, 500);
}

#[test]
fn effects_and_directions_map_to_powerpoint_effects() {
    // (animEffect, animEffectDirection) -> (effect, option)
    let table: &[(u8, u8, &str, &str)] = &[
        (0x00, 0, "appear", ""),
        (0x02, 0, "blinds", "vert"),
        (0x02, 1, "blinds", "horz"),
        (0x03, 0, "checkerboard", "across"),
        (0x05, 0, "dissolve", ""),
        (0x06, 0, "fade", ""),
        (0x08, 0, "randomBars", "horz"),
        (0x09, 7, "strips", "rd"),
        (0x0A, 0, "wipe", "r"),
        (0x0A, 1, "wipe", "b"),
        (0x0B, 0, "box", "out"),
        (0x0B, 1, "box", "in"),
        (0x0C, 4, "fly", "lt"),
        (0x0C, 7, "fly", "rb"),
        (0x0C, 8, "peek", "l"),
        (0x0D, 1, "split", "horzIn"),
        (0x0D, 2, "split", "vertOut"),
        (0x11, 0, "diamond", "out"),
        (0x1A, 4, "wheel", "4"),
        (0x1B, 0, "circle", "out"),
        (0x01, 0, "appear", ""),
    ];
    let shapes: Vec<Vec<u8>> =
        table.iter().enumerate().map(|(i, &(e, d, _, _))| shape(3000 + i as u32, "x", Some(one(e, d, i as i16 + 1)))).collect();
    let p = import(&shapes);
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), table.len());
    for (i, &(e, d, effect, option)) in table.iter().enumerate() {
        assert_eq!((a[i].effect.as_str(), a[i].option.as_str()), (effect, option), "animEffect {e:#x} dir {d}");
        assert_eq!(a[i].shape, p.slides[0].shapes[i].id);
    }
}

/// animBuildType 2 (by level-1 paragraph) builds the text paragraph by paragraph.
#[test]
fn a_paragraph_build_animates_by_paragraph() {
    let p = import(&[shape(2080, "One\rTwo\rThree", Some(Build { build: 2, ..one(0x05, 0, 1) }))]);
    let a = &p.slides[0].animations;
    assert!(!a.is_empty());
    assert!(a.iter().all(|x| x.effect == "dissolve"));
    assert!(a.iter().any(|x| x.text_build == TextBuild::ByParagraph || x.paragraph.is_some()), "{a:?}");
}
