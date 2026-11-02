//! Effects that iterate by word or letter (`p:iterate`) play unit by unit.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use deckcraft_model::anim::{Iterate, IterateDelay, IterateUnit, TextBuild};
use deckcraft_model::{AnimClass, AnimStart, Animation, Shape, ShapeId, Slide, TextBody, Xfrm};

use crate::{TextUnit, Timeline};

const W: f64 = 960.0;
const H: f64 = 540.0;
const EPS: f64 = 1e-6;

fn unit(para: usize, start: usize, end: usize) -> TextUnit {
    TextUnit { para, start, end }
}

/// One text shape (id 1) with `text`, and one 1-second With Previous effect iterating as asked.
fn timeline(text: &str, class: AnimClass, it: IterateUnit, backwards: bool, delay: IterateDelay) -> Timeline {
    let shape = Shape {
        id: ShapeId(1),
        name: "T".into(),
        xfrm: Some(Xfrm::new(100.0, 100.0, 400.0, 100.0)),
        text: Some(TextBody::from_text(text)),
        ..Default::default()
    };
    let a = Animation {
        shape: ShapeId(1),
        class,
        effect: "fade".into(),
        start: AnimStart::WithPrevious,
        duration_ms: 1000,
        text_build: match it {
            IterateUnit::Word => TextBuild::ByWord,
            IterateUnit::Letter => TextBuild::ByLetter,
            IterateUnit::Element => TextBuild::AsOne,
        },
        iterate: Some(Iterate { unit: it, backwards, delay }),
        ..Default::default()
    };
    Timeline::new(&Slide { shapes: vec![shape], animations: vec![a], ..Default::default() }, W, H)
}

fn shown(tl: &Timeline, u: TextUnit, t: f64) -> bool {
    tl.unit_state(ShapeId(1), u, 0, t).visible
}

#[test]
fn letters_are_units_and_whitespace_is_not() {
    let tl = timeline("ab cd", AnimClass::Entrance, IterateUnit::Letter, false, IterateDelay::Percent(10.0));
    assert_eq!(tl.unit_targets(ShapeId(1)), vec![unit(0, 0, 1), unit(0, 1, 2), unit(0, 3, 4), unit(0, 4, 5)]);
}

#[test]
fn words_are_units() {
    let tl = timeline("ab  cd", AnimClass::Entrance, IterateUnit::Word, false, IterateDelay::Percent(10.0));
    assert_eq!(tl.unit_targets(ShapeId(1)), vec![unit(0, 0, 2), unit(0, 4, 6)]);
}

#[test]
fn element_iteration_has_no_units() {
    let tl = timeline("ab cd", AnimClass::Entrance, IterateUnit::Element, false, IterateDelay::Percent(10.0));
    assert!(tl.unit_targets(ShapeId(1)).is_empty());
}

#[test]
fn percent_delay_staggers_letters_by_a_tenth_of_the_duration() {
    // 1 s fade, 10 % delay: letters start at 0, 0.1, 0.2, 0.3 s.
    let tl = timeline("ab cd", AnimClass::Entrance, IterateUnit::Letter, false, IterateDelay::Percent(10.0));
    let u = tl.unit_targets(ShapeId(1));
    assert_eq!(u.len(), 4);
    let first = tl.unit_state(ShapeId(1), u[0], 0, 0.05);
    assert!(first.visible && first.opacity > 0.0 && first.opacity < 1.0, "first letter fading in: {first:?}");
    assert!(!shown(&tl, u[1], 0.05), "second letter starts at 0.1 s");
    assert!(shown(&tl, u[1], 0.15));
    assert!(!shown(&tl, u[2], 0.15), "third letter starts at 0.2 s");
    assert!(!shown(&tl, u[3], 0.25), "last letter starts at 0.3 s");
    assert!(shown(&tl, u[3], 0.35));
    for &x in &u {
        let s = tl.unit_state(ShapeId(1), x, 0, 2.0);
        assert!(s.visible && (s.opacity - 1.0).abs() < EPS, "{x:?} done: {s:?}");
    }
    // The step lasts until the last letter's fade ends: 0.3 + 1.0 s.
    assert!((tl.step_duration(0) - 1.3).abs() < EPS, "step {}", tl.step_duration(0));
}

#[test]
fn absolute_delay_staggers_words() {
    let tl = timeline("ab cd", AnimClass::Entrance, IterateUnit::Word, false, IterateDelay::Ms(250));
    let u = tl.unit_targets(ShapeId(1));
    assert_eq!(u, vec![unit(0, 0, 2), unit(0, 3, 5)]);
    assert!(shown(&tl, u[0], 0.1));
    assert!(!shown(&tl, u[1], 0.2));
    assert!(shown(&tl, u[1], 0.3));
    assert!((tl.step_duration(0) - 1.25).abs() < EPS, "step {}", tl.step_duration(0));
}

#[test]
fn backwards_starts_with_the_last_letter() {
    let tl = timeline("ab cd", AnimClass::Entrance, IterateUnit::Letter, true, IterateDelay::Percent(10.0));
    assert!(shown(&tl, unit(0, 4, 5), 0.05));
    assert!(!shown(&tl, unit(0, 3, 4), 0.05));
    assert!(shown(&tl, unit(0, 3, 4), 0.15));
    assert!(!shown(&tl, unit(0, 0, 1), 0.25), "first letter plays last, at 0.3 s");
    assert!(shown(&tl, unit(0, 0, 1), 0.35));
}

#[test]
fn paragraphs_form_one_sequence() {
    let tl = timeline("ab\nc", AnimClass::Entrance, IterateUnit::Letter, false, IterateDelay::Percent(10.0));
    let u = tl.unit_targets(ShapeId(1));
    assert_eq!(u, vec![unit(0, 0, 1), unit(0, 1, 2), unit(1, 0, 1)]);
    assert!(!shown(&tl, u[2], 0.15));
    assert!(shown(&tl, u[2], 0.25));
}

#[test]
fn exit_letters_stay_until_their_turn() {
    let tl = timeline("abc", AnimClass::Exit, IterateUnit::Letter, false, IterateDelay::Percent(10.0));
    let u = tl.unit_targets(ShapeId(1));
    assert_eq!(u.len(), 3);
    let last = tl.unit_state(ShapeId(1), u[2], 0, 0.15);
    assert!(last.visible && (last.opacity - 1.0).abs() < EPS, "third letter not yet leaving: {last:?}");
    assert!(!shown(&tl, u[0], 2.0), "gone after its fade");
}

#[test]
fn shape_body_plays_with_the_first_unit() {
    let tl = timeline("ab cd", AnimClass::Entrance, IterateUnit::Letter, false, IterateDelay::Percent(10.0));
    assert!(tl.state(ShapeId(1), None, 0, 0.05).visible);
}

#[test]
fn long_text_caps_units_at_two_thousand_starts() {
    let text = "x".repeat(3000);
    let tl = timeline(&text, AnimClass::Entrance, IterateUnit::Letter, false, IterateDelay::Ms(1));
    assert_eq!(tl.unit_targets(ShapeId(1)).len(), 3000);
    // Units after the 2,000th share its start (1.999 s), so the step ends at 2.999 s, not 3.999 s.
    assert!((tl.step_duration(0) - 2.999).abs() < 1e-3, "step {}", tl.step_duration(0));
}
