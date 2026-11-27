//! Catalog entries for PowerPoint animation presets captured upstream (storytold/deckcraft#1506):
//! (class, preset id) -> effect id, default duration and first option.

use deckcraft_model::AnimClass;
use deckcraft_model::anim::{animation_info, effect_for_preset};

const CASES: &[(AnimClass, u32, &str, u32, Option<&str>)] = &[
    (AnimClass::Entrance, 17, "stretch", 500, Some("horz")),
    (AnimClass::Entrance, 27, "colorReveal", 80, None),
    (AnimClass::Entrance, 38, "swish", 1000, None),
    (AnimClass::Entrance, 58, "fold", 500, None),
    (AnimClass::Emphasis, 23, "contrastingColor", 500, None),
    (AnimClass::Exit, 7, "crawlOut", 5000, Some("b")),
    (AnimClass::Exit, 20, "wedgeOut", 2000, None),
    (AnimClass::Exit, 40, "unfoldOut", 1000, None),
];

#[test]
fn captured_presets_resolve_to_their_effects() {
    for &(class, preset, effect, dur, first) in CASES {
        assert_eq!(effect_for_preset(class, preset), Some(effect), "{class:?} preset {preset}");
        let info = animation_info(effect, class).expect(effect);
        assert_eq!(info.2, class, "{effect} class");
        assert_eq!(info.4, dur, "{effect} default duration");
        assert_eq!(info.5.first().copied(), first, "{effect} first option");
    }
}

#[test]
fn existing_presets_still_resolve() {
    assert_eq!(effect_for_preset(AnimClass::Entrance, 10), Some("fade"));
    assert_eq!(effect_for_preset(AnimClass::Entrance, 2), Some("fly"));
}
