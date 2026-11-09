//! Build sounds: `AnimationInfoAtom` ([MS-PPT] 2.13.4) `soundIdRef` (offset 8) played when `fSound`
//! (flags bit 4) is set, resolved through the document's `SoundCollectionContainer` like
//! transition and action sounds. The deck and sound collection come from `tests_sound.rs`.
#![allow(clippy::unwrap_used)]

use super::super::shape;
use super::{collection, deck, media};
use crate::record::build::{atom, container};

const ANIMATION_INFO: u16 = 0x1014;
const ANIMATION_INFO_ATOM: u16 = 0x0FF1;
const F_SOUND: u16 = 1 << 4;
const F_STOP_SOUND: u16 = 1 << 6;

/// An on-click "fade" (0x06) build, as one object, with the given flags, sound id and order.
fn build(flags: u16, sound_id: u32, order: i16) -> Vec<u8> {
    let mut a = vec![0u8; 28];
    a[4..6].copy_from_slice(&flags.to_le_bytes());
    a[8..12].copy_from_slice(&sound_id.to_le_bytes());
    a[16..18].copy_from_slice(&order.to_le_bytes());
    a[20] = 1;
    a[21] = 0x06;
    container(ANIMATION_INFO, 0, &[atom(ANIMATION_INFO_ATOM, 0, &a)])
}

/// Guard: a build without fSound plays silently, even with a sound id.
#[test]
fn a_build_without_f_sound_is_silent() {
    let p = deck(&[collection()], &[], &[shape(2049, &[build(0, 1, 1)])]);
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].effect, "fade");
    assert_eq!(a[0].sound, None);
}

#[test]
fn builds_play_their_sound() {
    let shapes = [shape(2049, &[build(F_SOUND, 1, 1)]), shape(2050, &[build(F_SOUND | F_STOP_SOUND, 2, 2)])];
    let p = deck(&[collection()], &[], &shapes);
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 2);
    assert_eq!(a[0].shape, p.slides[0].shapes[0].id);
    assert_eq!(media(&p, a[0].sound.unwrap()).0, "Applause.wav");
    assert_eq!(media(&p, a[1].sound.unwrap()).0, "Chime.aiff");
    // The sound changes nothing else about the build.
    assert_eq!((a[0].effect.as_str(), a[1].effect.as_str()), ("fade", "fade"));
    assert_eq!(p.media.len(), 2, "a referenced sound is not added twice");
}

#[test]
fn unknown_or_missing_sounds_keep_the_build_silent() {
    // 99: no such sound; 3: listed without data (skipped by the collection); 0: no sound.
    let shapes = [shape(2049, &[build(F_SOUND, 99, 1)]), shape(2050, &[build(F_SOUND, 3, 2)]), shape(2051, &[build(F_SOUND, 0, 3)])];
    let p = deck(&[collection()], &[], &shapes);
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 3, "the builds are kept");
    assert!(a.iter().all(|a| a.sound.is_none()), "{a:?}");
    // No sound collection at all.
    let p = deck(&[], &[], &[shape(2049, &[build(F_SOUND, 1, 1)])]);
    assert_eq!(p.slides[0].animations.len(), 1);
    assert_eq!(p.slides[0].animations[0].sound, None);
}
