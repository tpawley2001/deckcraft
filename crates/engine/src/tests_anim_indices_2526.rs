//! Animation commands edit only the effects named by `indices` (storytold/deckcraft#2526): the
//! Animation Pane's picked effects, not every effect of the selected shape.

use serde_json::json;

use crate::Session;

fn shape_with_two_effects() -> (Session, u32) {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    let id = s.execute("shape.insert", &json!({"preset": "rect", "rect": [10, 100, 100, 50]})).unwrap()["id"].as_u64().unwrap() as u32;
    s.execute("animation.add", &json!({"effect": "wipe", "class": "entr", "ids": [id]})).unwrap();
    s.execute("animation.add", &json!({"effect": "fade", "class": "exit", "ids": [id]})).unwrap();
    s.execute("edit.select", &json!({"ids": [id]})).unwrap();
    (s, id)
}

fn delays(s: &Session) -> Vec<u32> {
    s.doc().unwrap().current_slide().unwrap().animations.iter().map(|a| a.delay_ms).collect()
}

#[test]
fn indices_change_only_the_named_effect() {
    let (mut s, _) = shape_with_two_effects();
    assert_eq!(delays(&s).len(), 2, "two effects on the shape");
    let before = delays(&s);
    s.execute("animation.timing", &json!({"indices": [1], "delay": 10_000})).unwrap();
    let after = delays(&s);
    assert_eq!(after[0], before[0], "the entrance effect keeps its delay");
    assert_eq!(after[1], 10_000, "the picked exit effect is delayed");
}

#[test]
fn indices_can_name_several_effects() {
    let (mut s, _) = shape_with_two_effects();
    s.execute("animation.timing", &json!({"indices": [0, 1, 1], "duration": 2_000})).unwrap();
    let durs: Vec<u32> = s.doc().unwrap().current_slide().unwrap().animations.iter().map(|a| a.duration_ms).collect();
    assert!(durs.iter().all(|&d| d == 2_000), "{durs:?}");
}

#[test]
fn bad_indices_change_nothing() {
    let (mut s, _) = shape_with_two_effects();
    let before = delays(&s);
    assert!(s.execute("animation.timing", &json!({"indices": [0, 5], "delay": 3_000})).is_err(), "out of range");
    assert!(s.execute("animation.timing", &json!({"indices": [], "delay": 3_000})).is_err(), "empty");
    assert!(s.execute("animation.timing", &json!({"index": 0, "indices": [1], "delay": 3_000})).is_err(), "index and indices together");
    assert_eq!(delays(&s), before);
}

#[test]
fn without_indices_every_effect_of_the_selection_changes() {
    let (mut s, _) = shape_with_two_effects();
    s.execute("animation.timing", &json!({"delay": 1_000})).unwrap();
    assert!(delays(&s).iter().all(|&d| d == 1_000));
}
