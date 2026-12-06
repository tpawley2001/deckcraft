//! Stop Previous Sound on builds: `AnimationInfoAtom` ([MS-PPT] 2.13.4) flags bits 6-7 (`fStopSound`,
//! 1 = stop every playing sound when the build starts) read into `Animation::stop_sound`. A build
//! that plays its own sound keeps the sound instead. The deck and sound collection come from
//! `tests_sound.rs`.
#![allow(clippy::unwrap_used)]

use super::super::shape;
use super::{collection, deck};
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

/// `Animation::stop_sound`, read through the serialized model (`stopSound`, absent when false).
fn stop_sound(a: &deckcraft_model::anim::Animation) -> bool {
    serde_json::to_value(a).unwrap().get("stopSound").and_then(|v| v.as_bool()).unwrap_or(false)
}

#[test]
fn a_build_with_f_stop_sound_stops_previous_sounds() {
    let p = deck(&[collection()], &[], &[shape(2049, &[build(F_STOP_SOUND, 0, 1)])]);
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].effect, "fade");
    assert_eq!(a[0].sound, None);
    assert!(stop_sound(&a[0]), "fStopSound = 1 must set stop_sound: {:?}", serde_json::to_value(&a[0]).unwrap());
}

/// Guard: no flag, no stop.
#[test]
fn a_build_without_f_stop_sound_does_not_stop_sounds() {
    let p = deck(&[collection()], &[], &[shape(2049, &[build(0, 0, 1)])]);
    assert!(!stop_sound(&p.slides[0].animations[0]));
}

/// The two-bit field means "stop" only when it is 1.
#[test]
fn only_the_value_one_stops_sounds() {
    let p = deck(&[collection()], &[], &[shape(2049, &[build(2 << 6, 0, 1)]), shape(2050, &[build(F_STOP_SOUND, 0, 2)])]);
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 2);
    assert!(!stop_sound(&a[0]), "fStopSound = 2 is not a stop");
    assert!(stop_sound(&a[1]));
}

/// A build that plays a sound keeps the sound; it is not also a stop.
#[test]
fn a_build_sound_wins_over_stop_previous_sound() {
    let p = deck(&[collection()], &[], &[shape(2049, &[build(F_SOUND | F_STOP_SOUND, 1, 1)]), shape(2050, &[build(F_STOP_SOUND, 0, 2)])]);
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 2);
    assert!(a[0].sound.is_some());
    assert!(!stop_sound(&a[0]), "the sound wins");
    assert!(stop_sound(&a[1]), "the next build still stops sounds");
}
