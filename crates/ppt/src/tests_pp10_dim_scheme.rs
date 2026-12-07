//! "Dim after animation" colours and `colorBy` scheme colours of the PowerPoint 2002+ timing tree
//! (`TimeColorBehaviorAtom`, 0xF135, [MS-PPT] 2.8.53 / 2.8.55): a colour-scheme index (model 2) resolves
//! against the slide's scheme. Child module of `tests_pp10`: reuses its record builders.
#![allow(clippy::unwrap_used)]

use super::*;
use deckcraft_model::{ColorRef, Rgba, SchemeSlot};

const COLOR_CONTAINER: u16 = 0xF12C;
const COLOR: u16 = 0xF135;
const SUB_EFFECT: u16 = 0xF145;
/// Change Fill Color emphasis preset.
const FILL_COLOR: i32 = 1;

/// A 16-byte colour: model then three components.
fn colour(model: u32, c: [i32; 3]) -> Vec<u8> {
    let mut v = model.to_le_bytes().to_vec();
    for x in c {
        v.extend_from_slice(&x.to_le_bytes());
    }
    v
}

/// A colour behaviour on `spid` with flag word `flags` and the given by and to colours (from is zero).
fn color_behaviour(spid: u32, flags: u32, by: (u32, [i32; 3]), to: (u32, [i32; 3])) -> Vec<u8> {
    let mut a = Vec::new();
    a.extend_from_slice(&flags.to_le_bytes());
    a.extend_from_slice(&0u32.to_le_bytes()); // colorSpace
    a.extend_from_slice(&0u32.to_le_bytes()); // colorDirection
    a.extend_from_slice(&colour(by.0, by.1));
    a.extend_from_slice(&[0u8; 16]); // colorFrom
    a.extend_from_slice(&colour(to.0, to.1));
    assert_eq!(a.len(), 60);
    let common = container(BEHAVIOR_CONTAINER, 0, &[atom(BEHAVIOR, 0, &[0; 16]), target(0, spid, (0, 0))]);
    container(COLOR_CONTAINER, 0, &[atom(COLOR, 0, &a), common])
}

fn color_node(spid: u32, flags: u32, by: (u32, [i32; 3]), to: (u32, [i32; 3])) -> Vec<u8> {
    container(EXT_TIME_NODE, 0, &[node_atom(BEHAVIOUR, Some(2000)), begin(0), color_behaviour(spid, flags, by, to)])
}

fn import_emphasis(spid: u32, behaviours: Vec<Vec<u8>>) -> deckcraft_model::Presentation {
    let f = fx(CLICK, EMPHASIS, FILL_COLOR, spid);
    let tree = root(vec![main_sequence(vec![click(vec![(0, vec![effect_with(f, behaviours)])])])]);
    import_with(&[plain(spid)], Some(ppt10(&[tree])))
}

/// A "dim after" sub-effect whose colour behaviour has to-colour `to`.
fn dim_sub(spid: u32, to: (u32, [i32; 3])) -> Vec<u8> {
    container(SUB_EFFECT, 0, &[node_atom(BEHAVIOUR, Some(1)), props(&[boolean(AFTER_EFFECT, true)]), color_behaviour(spid, 0x04, (0, [0; 3]), to)])
}

/// The test deck's master scheme puts (0, 0xCC, 0) at index 4 (accent 1).
fn accent1(p: &deckcraft_model::Presentation) -> Rgba {
    let accent = p.masters[0].theme.colors.get(SchemeSlot::Accent1);
    assert_eq!(accent, Rgba::rgb(0, 0xCC, 0));
    accent
}

/// Dim to a scheme colour (model 2, index 4) dims to that slide scheme colour, as "RRGGBB".
#[test]
fn dim_after_scheme_index_resolves() {
    let p = import_emphasis(4301, vec![behaviour(4301, 0, Some(2000)), dim_sub(4301, (2, [4, 0, 0]))]);
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1, "{a:?}");
    accent1(&p);
    assert_eq!(a[0].after.as_deref(), Some("00CC00"));
    assert_eq!(a[0].color, None, "the dim is not the effect's colour");
}

/// RGB dims are unchanged; an out-of-range scheme index or HSL model gives no dim colour.
#[test]
fn dim_after_rgb_kept_bad_index_dropped() {
    for (to, want) in [((0, [128, 64, 255]), Some("8040FF")), ((2, [8, 0, 0]), None), ((1, [10, 20, 30]), None)] {
        let p = import_emphasis(4302, vec![behaviour(4302, 0, Some(2000)), dim_sub(4302, to)]);
        let a = &p.slides[0].animations;
        assert_eq!(a.len(), 1, "{a:?}");
        assert_eq!(a[0].after.as_deref(), want, "{to:?}");
    }
}

/// With only the by-flag set, a colorBy scheme index (model 2) is the effect's colour.
#[test]
fn color_by_scheme_index_is_the_effect_colour() {
    let p = import_emphasis(4303, vec![color_node(4303, 0x01, (2, [4, 0, 0]), (0, [0; 3]))]);
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!(a[0].effect, "fillColor");
    assert_eq!(a[0].color, Some(ColorRef::rgb(accent1(&p))));
}

/// colorTo wins over colorBy when both flags are set.
#[test]
fn color_to_wins_over_color_by() {
    let p = import_emphasis(4304, vec![color_node(4304, 0x05, (2, [4, 0, 0]), (0, [10, 20, 30]))]);
    assert_eq!(p.slides[0].animations[0].color, Some(ColorRef::rgb(Rgba::rgb(10, 20, 30))));
}

/// RGB and HSL colorBy values are offsets, not colours; a bad index is nothing: no colour, effect kept.
#[test]
fn color_by_offsets_and_bad_index_give_no_colour() {
    for by in [(0, [10, 0, 0]), (1, [128, 0, 0]), (2, [8, 0, 0]), (7, [1, 2, 3])] {
        let p = import_emphasis(4305, vec![color_node(4305, 0x01, by, (0, [0; 3]))]);
        let a = &p.slides[0].animations;
        assert_eq!(a.len(), 1, "{a:?}");
        assert_eq!(a[0].effect, "fillColor");
        assert_eq!(a[0].color, None, "{by:?}");
    }
}
