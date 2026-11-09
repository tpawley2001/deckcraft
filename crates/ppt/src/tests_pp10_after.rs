//! Text animated by word / by letter (`TimeIterateDataAtom`, 0xF140) and "Hide after animation"
//! sub-effects (`TimeSubEffectContainer`, 0xF145) read from the PowerPoint 2002+ timing tree.
//! Child module of `tests_pp10`: reuses its record builders. Record layouts were checked against
//! real PowerPoint-saved decks (20-byte iterate atoms such as `5.0, 2, 1, 1, 0x0E`).
#![allow(clippy::unwrap_used)]

use deckcraft_model::anim::{Iterate, IterateDelay, IterateUnit, TextBuild};

use super::*;

/// `RT_TimeIterateData`.
const ITERATE: u16 = 0xF140;
/// `RT_TimeSubEffectContainer`.
const SUB_EFFECT: u16 = 0xF145;
/// `RT_TimeStringListContainer` (attribute names, instance 1).
const STRING_LIST: u16 = 0xF13E;

fn iterate(interval: f32, kind: u32, direction: u32, interval_type: u32, flags: u32) -> Vec<u8> {
    let mut b = interval.to_le_bytes().to_vec();
    for v in [kind, direction, interval_type, flags] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    atom(ITERATE, 0, &b)
}

fn string(id: u16, s: &str) -> Vec<u8> {
    let mut b = vec![3u8];
    b.extend(utf16(s));
    b.extend_from_slice(&[0, 0]);
    atom(VARIANT, id, &b)
}

/// A "Hide after animation" sub-effect as PowerPoint writes it: set `attr` to `to` on `spid`.
fn sub_effect(spid: u32, after_effect: bool, attr: &str, to: &str) -> Vec<u8> {
    let names = container(STRING_LIST, 1, &[string(0, attr)]);
    let mut b16 = [0u8; 16];
    b16[0] = 4;
    let common = container(BEHAVIOR_CONTAINER, 0, &[atom(BEHAVIOR, 0, &b16), names, target(0, spid, (0, 0))]);
    let mut set_atom = [0u8; 8];
    set_atom[0] = 1;
    set_atom[4] = 1;
    let set = container(SET_BEHAVIOR_CONTAINER, 0, &[atom(SET_BEHAVIOR, 0, &set_atom), string(1, to), common]);
    container(SUB_EFFECT, 0, &[node_atom(BEHAVIOUR, Some(1)), props(&[boolean(AFTER_EFFECT, after_effect)]), set])
}

/// One on-click entrance (Fly In, preset 2) of shape `spid` with `extra` records on the effect node.
fn import_one(spid: u32, extra: Vec<Vec<u8>>) -> deckcraft_model::Presentation {
    let f = fx(CLICK, ENTRANCE, 2, spid);
    let mut behaviours = vec![set_visible(spid), behaviour(spid, 0, f.dur)];
    behaviours.extend(extra);
    let tree = root(vec![main_sequence(vec![click(vec![(0, vec![effect_with(f, behaviours)])])])]);
    import_with(&[plain(spid)], Some(ppt10(&[tree])))
}

/// By letter, 5 % of the effect duration between letters (type 2, interval type 1).
#[test]
fn by_letter_percent_delay() {
    let p = import_one(3101, vec![iterate(5.0, 2, 1, 1, 0x0E)]);
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!(a[0].iterate, Some(Iterate { unit: IterateUnit::Letter, backwards: false, delay: IterateDelay::Percent(5.0) }));
    assert_eq!(a[0].text_build, TextBuild::ByLetter);
    assert_eq!(a[0].after, None);
}

/// By word, 0.075 s between words (type 1, interval type 0 = seconds) -> 75 ms.
#[test]
fn by_word_seconds_delay() {
    let p = import_one(3102, vec![iterate(0.075, 1, 1, 0, 0x0E)]);
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!(a[0].iterate, Some(Iterate { unit: IterateUnit::Word, backwards: false, delay: IterateDelay::Ms(75) }));
    assert_eq!(a[0].text_build, TextBuild::ByWord);
}

/// All at once (type 0), a type-not-used flag, and a truncated atom leave the effect as one piece.
#[test]
fn all_at_once_and_unusable_atoms_do_not_iterate() {
    let short = atom(ITERATE, 0, &[0u8; 12]);
    for extra in [iterate(10.0, 0, 0, 1, 0x0E), iterate(10.0, 2, 0, 1, 0x0C), short] {
        let p = import_one(3103, vec![extra]);
        let a = &p.slides[0].animations;
        assert_eq!(a.len(), 1, "{a:?}");
        assert_eq!(a[0].iterate, None, "{a:?}");
        assert_eq!(a[0].text_build, TextBuild::AsOne, "{a:?}");
    }
}

/// Without the interval flags the delay is the 10 % default; the direction counts only when its
/// flag (bit 0) is set.
#[test]
fn default_delay_and_direction_flag() {
    let p = import_one(3104, vec![iterate(0.5, 1, 1, 0, 0x02)]);
    let it = p.slides[0].animations[0].iterate;
    assert_eq!(it, Some(Iterate { unit: IterateUnit::Word, backwards: false, delay: IterateDelay::Percent(10.0) }));
    let p = import_one(3105, vec![iterate(5.0, 2, 1, 1, 0x0F)]);
    let it = p.slides[0].animations[0].iterate;
    assert_eq!(it, Some(Iterate { unit: IterateUnit::Letter, backwards: true, delay: IterateDelay::Percent(5.0) }));
}

/// "Hide after animation": the sub-effect sets the effect's after-effect and adds no animation.
#[test]
fn hide_after_animation_sub_effect() {
    let p = import_one(3106, vec![sub_effect(3106, true, "style.visibility", "hidden")]);
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!(a[0].after.as_deref(), Some("hide"));
    assert_eq!((a[0].effect.as_str(), a[0].duration_ms), ("fly", 500), "sub-effects don't change the effect");
}

/// Sub-effects that aren't a visibility hide, or aren't after-effects, are ignored.
#[test]
fn other_sub_effects_are_ignored() {
    for sub in [
        sub_effect(3107, false, "style.visibility", "hidden"),
        sub_effect(3107, true, "style.visibility", "visible"),
        sub_effect(3107, true, "style.color", "hidden"),
    ] {
        let p = import_one(3107, vec![sub]);
        let a = &p.slides[0].animations;
        assert_eq!(a.len(), 1, "{a:?}");
        assert_eq!(a[0].after, None, "{a:?}");
    }
}
