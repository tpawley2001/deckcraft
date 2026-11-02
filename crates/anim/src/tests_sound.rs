//! Animation sounds (Effect Options > Sound) are cued when their effect starts.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use deckcraft_model::anim::TextBuild;
use deckcraft_model::{AnimClass, AnimStart, Animation, MediaId, Shape, ShapeId, Slide, TextBody, Xfrm};

use crate::Timeline;

const W: f64 = 960.0;
const H: f64 = 540.0;
const NEG: f64 = f64::NEG_INFINITY;

fn shape(id: u32) -> Shape {
    Shape { id: ShapeId(id), name: format!("S{id}"), xfrm: Some(Xfrm::new(100.0, 100.0, 200.0, 100.0)), ..Default::default() }
}

fn fade(shape: u32, start: AnimStart, delay_ms: u32, sound: Option<u32>) -> Animation {
    Animation {
        shape: ShapeId(shape),
        class: AnimClass::Entrance,
        effect: "fade".into(),
        start,
        duration_ms: 1000,
        delay_ms,
        sound: sound.map(MediaId),
        ..Default::default()
    }
}

fn timeline(shapes: Vec<Shape>, anims: Vec<Animation>) -> Timeline {
    Timeline::new(&Slide { shapes, animations: anims, ..Default::default() }, W, H)
}

#[test]
fn sounds_cue_when_their_effect_starts() {
    let tl = timeline(
        vec![shape(1), shape(2), shape(3)],
        vec![fade(1, AnimStart::OnClick, 0, Some(7)), fade(2, AnimStart::WithPrevious, 500, Some(8)), fade(3, AnimStart::OnClick, 0, None)],
    );
    assert_eq!(tl.steps(), 2);
    assert_eq!(tl.sound_cues(0, NEG, 0.0), vec![(0, MediaId(7))]);
    assert!(tl.sound_cues(0, 0.0, 0.4).is_empty(), "set off once; the second waits for its delay");
    assert_eq!(tl.sound_cues(0, 0.4, 0.6), vec![(1, MediaId(8))]);
    assert!(tl.sound_cues(0, 0.6, f64::INFINITY).is_empty());
    assert!(tl.sound_cues(1, NEG, f64::INFINITY).is_empty(), "no sound on the third effect");
}

#[test]
fn whole_step_lists_sounds_in_start_order() {
    let tl = timeline(vec![shape(1), shape(2)], vec![fade(1, AnimStart::OnClick, 300, Some(1)), fade(2, AnimStart::WithPrevious, 0, Some(2))]);
    assert_eq!(tl.sound_cues(0, NEG, f64::INFINITY), vec![(1, MediaId(2)), (0, MediaId(1))]);
}

#[test]
fn paragraph_build_sounds_once() {
    let mut s = shape(1);
    s.text = Some(TextBody::from_text("one\ntwo\nthree"));
    let mut a = fade(1, AnimStart::WithPrevious, 0, Some(5));
    a.text_build = TextBuild::ByParagraph;
    let tl = timeline(vec![s], vec![a]);
    assert_eq!(tl.sound_cues(0, NEG, f64::INFINITY), vec![(0, MediaId(5))]);
}

#[test]
fn triggered_effects_are_not_main_sequence_cues() {
    let mut a = fade(1, AnimStart::OnClick, 0, Some(9));
    a.trigger = Some(ShapeId(2));
    let tl = timeline(vec![shape(1), shape(2)], vec![a]);
    for step in 0..2 {
        assert!(tl.sound_cues(step, NEG, f64::INFINITY).is_empty());
    }
}
