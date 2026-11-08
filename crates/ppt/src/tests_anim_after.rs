//! `AnimationInfoAtom` fields beyond the build itself: the dim colour after the build
//! (`animAfterEffect` = 1 with `dimColor`, a ColorIndexStruct) and text built by word or by
//! letter (`textBuildSubEffect`, [MS-PPT] 2.13.4). The slide uses `tests.rs::master()`, whose
//! scheme is FFFFFF, 000000, 808080, 000099, 00CC00, 0000FF, 00FF00, FF0000.
#![allow(clippy::unwrap_used)]

use deckcraft_model::anim::{IterateUnit, TextBuild};

use super::super::{anchor, fsp, text_box};
use super::{ANIMATION_INFO, ANIMATION_INFO_ATOM, import};
use crate::doc::rt;
use crate::record::build::{atom, container};

/// A text rectangle with a fade build (order `spid`), the given dim colour, after effect and
/// text sub-build.
fn shape(spid: u32, dim: [u8; 4], after: u8, sub: u8, build: u8) -> Vec<u8> {
    let mut a = vec![0u8; 28];
    a[0..4].copy_from_slice(&dim);
    a[16..18].copy_from_slice(&(spid as i16).to_le_bytes());
    a[20] = build;
    a[21] = 0x06;
    a[23] = after;
    a[24] = sub;
    let data = container(rt::CLIENT_DATA, 0, &[container(ANIMATION_INFO, 0, &[atom(ANIMATION_INFO_ATOM, 0, &a)])]);
    container(rt::SP_CONTAINER, 0, &[fsp(1, spid, 0xA00), anchor(100, 100, 400, 400), data, text_box(4, "One two\rThree", &[])])
}

#[test]
fn dim_after_build_takes_the_scheme_or_rgb_colour() {
    let p = import(&[
        shape(1, [0, 0, 0, 3], 1, 0, 1),
        shape(2, [0, 0, 0, 5], 1, 0, 1),
        shape(3, [0x12, 0x34, 0x56, 0xFE], 1, 0, 1),
        shape(4, [0x12, 0x34, 0x56, 0x09], 1, 0, 1),
        shape(5, [0x12, 0x34, 0x56, 0xFE], 0, 0, 1),
    ]);
    let after: Vec<_> = p.slides[0].animations.iter().map(|a| a.after.as_deref()).collect();
    assert_eq!(after, [Some("000099"), Some("0000FF"), Some("123456"), None, None]);
}

#[test]
fn text_builds_by_word_and_by_letter() {
    let p = import(&[shape(1, [0; 4], 0, 1, 1), shape(2, [0; 4], 0, 2, 1)]);
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 2);
    assert_eq!((a[0].text_build, a[0].iterate.map(|i| (i.unit, i.backwards))), (TextBuild::ByWord, Some((IterateUnit::Word, false))));
    assert_eq!((a[1].text_build, a[1].iterate.map(|i| (i.unit, i.backwards))), (TextBuild::ByLetter, Some((IterateUnit::Letter, false))));
}

#[test]
fn by_paragraph_builds_iterate_inside_each_paragraph() {
    let p = import(&[shape(1, [0; 4], 0, 1, 2)]);
    let a = &p.slides[0].animations[0];
    assert_eq!(a.text_build, TextBuild::ByParagraph);
    assert_eq!(a.iterate.map(|i| i.unit), Some(IterateUnit::Word));
}

/// Guard: sub-effect 0 (and unknown values) keep the text built all at once, without iteration.
#[test]
fn no_sub_effect_means_no_iteration() {
    let p = import(&[shape(1, [0; 4], 0, 0, 1), shape(2, [0; 4], 0, 7, 1)]);
    for a in &p.slides[0].animations {
        assert_eq!((a.text_build, a.iterate), (TextBuild::AsOne, None));
    }
}
