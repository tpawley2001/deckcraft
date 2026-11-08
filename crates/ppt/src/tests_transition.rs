//! Slide transitions read from `SlideShowSlideInfoAtom` ([MS-PPT] 2.6.6). The deck is the one
//! `super::streams` builds; only the 16 bytes of its slide's info atom are replaced.
#![allow(clippy::unwrap_used)]

use deckcraft_model::Presentation;
use deckcraft_model::anim::Transition;

#[path = "tests_ruler.rs"]
mod ruler;

use super::streams;

const MANUAL: u16 = 1 << 0; // A - fManualAdvance
const HIDDEN: u16 = 1 << 2; // C - fHidden
const STOP_SOUND: u16 = 1 << 8; // I - fStopSound
const AUTO: u16 = 1 << 10; // K - fAutoAdvance

/// slideTime, soundIdRef 0, effectDirection, effectType, flags, speed, 3 unused bytes.
fn info(effect_type: u8, direction: u8, flags: u16, speed: u8, slide_time: i32) -> [u8; 16] {
    let mut b = [0u8; 16];
    b[0..4].copy_from_slice(&slide_time.to_le_bytes());
    b[8] = direction;
    b[9] = effect_type;
    b[10..12].copy_from_slice(&flags.to_le_bytes());
    b[12] = speed;
    b
}

fn deck(info: [u8; 16]) -> Presentation {
    let (cu, mut doc, pics) = streams(0xE391_C05F);
    // RecordHeader: recVer/recInstance 0, recType 0x03F9, recLen 16.
    let header = [0u8, 0, 0xF9, 0x03, 0x10, 0, 0, 0];
    let at = doc.windows(8).position(|w| w == header).expect("the slide's SlideShowSlideInfoAtom") + 8;
    doc[at..at + 16].copy_from_slice(&info);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn transition(effect_type: u8, direction: u8, flags: u16, speed: u8, slide_time: i32) -> Transition {
    let p = deck(info(effect_type, direction, flags, speed, slide_time));
    p.slides[0].transition.clone().expect("the slide has a transition")
}

fn kind(effect_type: u8, direction: u8) -> (String, String) {
    let t = transition(effect_type, direction, MANUAL, 1, 0);
    (t.kind, t.option)
}

#[test]
fn effect_types_map_to_transitions() {
    // (effectType, effectDirection) -> (kind, option), from the [MS-PPT] 2.6.6 effectType table.
    let cases: &[(u8, u8, &str, &str)] = &[
        (0, 1, "cut", "throughBlack"),
        (1, 0, "random", ""),
        (2, 0, "blinds", "vert"),
        (2, 1, "blinds", "horz"),
        (3, 0, "checker", "horz"),
        (3, 1, "checker", "vert"),
        (4, 3, "cover", "d"),
        (4, 7, "cover", "rd"),
        (5, 0, "dissolve", ""),
        (6, 0, "fade", "throughBlack"),
        (7, 0, "uncover", "l"),
        (8, 1, "randomBar", "vert"),
        (9, 6, "wipe", "ld"),
        (10, 1, "wipe", "u"),
        (11, 0, "shape", "out"),
        (11, 1, "shape", "in"),
        (13, 1, "split", "horzIn"),
        (13, 2, "split", "vertOut"),
        (17, 0, "shape", "diamond"),
        (18, 0, "shape", "plus"),
        (19, 0, "clock", "wedge"),
        (20, 2, "push", "r"),
        (21, 1, "comb", "vert"),
        (22, 0, "zoom", "rotate"),
        (23, 0, "fade", "smoothly"),
        (26, 3, "clock", "clockwise"),
        (27, 0, "shape", "circle"),
    ];
    for &(ty, dir, k, o) in cases {
        assert_eq!(kind(ty, dir), (k.to_string(), o.to_string()), "effectType {ty} effectDirection {dir}");
    }
}

#[test]
fn no_effect_is_no_transition() {
    // Cut not through black "is the same as no transition at all"; 255 MUST be ignored.
    // Either no transition at all or kind "none" is fine.
    for ty in [0u8, 255] {
        let p = deck(info(ty, 0, MANUAL, 1, 0));
        assert_eq!(p.slides[0].transition.as_ref().map_or("none", |t| t.kind.as_str()), "none", "effectType {ty}");
    }
    // An automatic advance with no effect is still kept.
    let t = transition(0, 0, AUTO, 1, 3000);
    assert_eq!((t.kind.as_str(), t.advance_after_ms), ("none", Some(3000)));
}

#[test]
fn speed_sets_the_duration() {
    // speed 0x00 = 0.75 s, 0x01 = 0.5 s, 0x02 = 0.25 s.
    for (speed, ms) in [(0u8, 750u32), (1, 500), (2, 250)] {
        assert_eq!(transition(6, 0, MANUAL, speed, 0).duration_ms, ms, "speed {speed}");
    }
}

#[test]
fn advance_on_click_and_after_time() {
    let t = transition(5, 0, MANUAL | AUTO, 1, 4500);
    assert!(t.advance_on_click);
    assert_eq!(t.advance_after_ms, Some(4500));

    // slideTime is ignored unless fAutoAdvance is set.
    let t = transition(5, 0, MANUAL, 1, 4500);
    assert!(t.advance_on_click);
    assert_eq!(t.advance_after_ms, None);

    let t = transition(5, 0, AUTO, 1, 2000);
    assert!(!t.advance_on_click);
    assert_eq!(t.advance_after_ms, Some(2000));
}

#[test]
fn stop_sound_and_hidden_are_kept() {
    let p = deck(info(5, 0, MANUAL | STOP_SOUND | HIDDEN, 1, 0));
    assert!(p.slides[0].hidden);
    assert!(p.slides[0].transition.as_ref().unwrap().stop_sound);
}

#[test]
fn hidden_slide_without_an_effect_keeps_its_hidden_flag() {
    // Guard: the existing fixture (only fHidden set) still imports as a hidden slide.
    let p = deck(info(0, 0, HIDDEN, 0, 0));
    assert!(p.slides[0].hidden);
}
