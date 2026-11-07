//! Slide transitions from `SlideShowSlideInfoAtom` ([MS-PPT] 2.6.6).
//!
//! The atom holds the advance timing (on click, after a time), the effect (`effectType` with an
//! `effectDirection`) and its speed. Effects map to the transition ids the .pptx reader uses. The
//! atom also names the sound the transition plays (`soundIdRef`, with `fSound` and `fLoopSound`).

use std::collections::HashMap;

use deckcraft_model::MediaId;
use deckcraft_model::anim::Transition;

use crate::record::Rec;

const MANUAL_ADVANCE: u16 = 1 << 0;
const STOP_SOUND: u16 = 1 << 8;
const AUTO_ADVANCE: u16 = 1 << 10;
const SOUND: u16 = 1 << 4;
const LOOP_SOUND: u16 = 1 << 6;
/// Upper bound for an automatic advance: just under a day.
const MAX_ADVANCE_MS: i32 = 86_399_000;

/// `(effectType, first effectDirection, (kind, option) per direction from the first)`.
/// A direction outside a row's range uses its first entry.
const EFFECTS: &[(u8, u8, &[(&str, &str)])] = &[
    (0, 0, &[("none", ""), ("cut", "throughBlack")]),
    (1, 0, &[("random", "")]),
    (2, 0, &[("blinds", "vert"), ("blinds", "horz")]),
    (3, 0, &[("checker", "horz"), ("checker", "vert")]),
    (4, 0, &DIAGONAL_COVER),
    (5, 0, &[("dissolve", "")]),
    (6, 0, &[("fade", "throughBlack")]),
    (7, 0, &DIAGONAL_UNCOVER),
    (8, 0, &[("randomBar", "horz"), ("randomBar", "vert")]),
    (9, 4, &[("wipe", "lu"), ("wipe", "ru"), ("wipe", "ld"), ("wipe", "rd")]),
    (10, 0, &[("wipe", "l"), ("wipe", "u"), ("wipe", "r"), ("wipe", "d")]),
    (11, 0, &[("shape", "out"), ("shape", "in")]),
    (13, 0, &[("split", "horzOut"), ("split", "horzIn"), ("split", "vertOut"), ("split", "vertIn")]),
    (17, 0, &[("shape", "diamond")]),
    (18, 0, &[("shape", "plus")]),
    (19, 0, &[("clock", "wedge")]),
    (20, 0, &[("push", "l"), ("push", "u"), ("push", "r"), ("push", "d")]),
    (21, 0, &[("comb", "horz"), ("comb", "vert")]),
    (22, 0, &[("zoom", "rotate")]),
    (23, 0, &[("fade", "smoothly")]),
    (26, 0, &[("clock", "clockwise")]),
    (27, 0, &[("shape", "circle")]),
];

const DIAGONAL_COVER: [(&str, &str); 8] = eight("cover");
const DIAGONAL_UNCOVER: [(&str, &str); 8] = eight("uncover");

/// The eight directions of cover and uncover, in `effectDirection` order.
const fn eight(kind: &'static str) -> [(&'static str, &'static str); 8] {
    [(kind, "l"), (kind, "u"), (kind, "r"), (kind, "d"), (kind, "lu"), (kind, "ru"), (kind, "ld"), (kind, "rd")]
}

/// The `(kind, option)` for an effect; unknown types (and 255, "ignore") are `none`.
fn effect(effect_type: u8, direction: u8) -> (&'static str, &'static str) {
    let Some((_, first, row)) = EFFECTS.iter().find(|(t, _, _)| *t == effect_type) else { return ("none", "") };
    let at = usize::from(direction.wrapping_sub(*first));
    row.get(at).or_else(|| row.first()).copied().unwrap_or(("none", ""))
}

/// The transition a `SlideShowSlideInfoAtom` describes, or `None` when it neither animates, plays a
/// sound nor changes how the slide advances (the same as no transition). `sounds` maps a
/// `soundIdRef` to the media item it became.
pub fn read(info: &Rec<'_>, sounds: &HashMap<u32, MediaId>) -> Option<Transition> {
    let slide_time = info.i32(0).unwrap_or(0);
    let direction = info.u8(8).unwrap_or(0);
    let effect_type = info.u8(9).unwrap_or(0);
    let flags = info.u16(10).unwrap_or(0);
    let speed = info.u8(12).unwrap_or(1);
    let (kind, option) = effect(effect_type, direction);
    let advance_on_click = flags & MANUAL_ADVANCE != 0;
    let advance_after_ms = (flags & AUTO_ADVANCE != 0).then(|| slide_time.clamp(0, MAX_ADVANCE_MS).unsigned_abs());
    let stop_sound = flags & STOP_SOUND != 0;
    let sound = if flags & SOUND != 0 { info.u32(4).and_then(|id| sounds.get(&id).copied()) } else { None };
    if kind == "none" && advance_on_click && advance_after_ms.is_none() && !stop_sound && sound.is_none() {
        return None;
    }
    let duration_ms = match speed {
        0 => 750,
        2 => 250,
        _ => 500,
    };
    Some(Transition {
        kind: kind.into(),
        option: option.into(),
        duration_ms,
        advance_on_click,
        advance_after_ms,
        stop_sound,
        sound,
        sound_loop: sound.is_some() && flags & LOOP_SOUND != 0,
        ..Transition::default()
    })
}

#[cfg(test)]
mod tests {
    use super::effect;

    #[test]
    fn out_of_range_directions_use_the_first_option() {
        assert_eq!(effect(9, 0), ("wipe", "lu"));
        assert_eq!(effect(9, 200), ("wipe", "lu"));
        assert_eq!(effect(4, 8), ("cover", "l"));
        assert_eq!(effect(0, 9), ("none", ""));
        assert_eq!(effect(255, 0), ("none", ""));
        assert_eq!(effect(26, 8), ("clock", "clockwise"));
    }
}
