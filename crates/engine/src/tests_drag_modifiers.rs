//! Move-drag modifiers as in PowerPoint: Ctrl drags a copy, Alt moves without snapping.

use serde_json::json;

use crate::Session;
use crate::tools::{Mods, PointerEvent, PointerKind};

const CTRL: Mods = Mods::keys(false, false, true);
const CTRL_SHIFT: Mods = Mods::keys(true, false, true);
const ALT: Mods = Mods::keys(false, true, false);

/// A blank slide with one 100 pt square at (100, 100) and a 10 pt snapping grid.
fn setup() -> (Session, u64) {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    s.prefs.snap_to_grid = true;
    s.prefs.grid_spacing = 10.0;
    let id = s.execute("shape.insert", &json!({"preset": "rect", "rect": [100, 100, 100, 100]})).unwrap()["id"].as_u64().unwrap();
    (s, id)
}

fn drag(s: &mut Session, from: (f64, f64), to: (f64, f64), mods: Mods) {
    let ev = |kind, (x, y): (f64, f64)| PointerEvent { kind, x, y, mods, tol: 3.0, pressure: None };
    s.pointer(ev(PointerKind::Down, from)).unwrap();
    s.pointer(ev(PointerKind::Drag, ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0))).unwrap();
    s.pointer(ev(PointerKind::Drag, to)).unwrap();
    s.pointer(ev(PointerKind::Up, to)).unwrap();
}

fn count(s: &Session) -> usize {
    s.doc().unwrap().shapes().len()
}

fn pos(s: &Session, id: u64) -> (f64, f64) {
    let x = s.doc().unwrap().shapes().iter().find(|sh| sh.id.0 as u64 == id).and_then(|sh| sh.xfrm).unwrap();
    (x.x, x.y)
}

fn other(s: &Session, id: u64) -> u64 {
    s.doc().unwrap().shapes().iter().map(|sh| sh.id.0 as u64).find(|&o| o != id).unwrap()
}

#[test]
fn ctrl_drag_copies_in_one_undo_step() {
    let (mut s, id) = setup();
    s.execute("edit.select", &json!({"ids": [id]})).unwrap();
    let n = count(&s);
    drag(&mut s, (150.0, 150.0), (233.0, 150.0), CTRL);
    assert_eq!(count(&s), n + 1, "a copy was dropped");
    assert_eq!(pos(&s, id), (100.0, 100.0), "the original stays");
    let copy = other(&s, id);
    assert!(pos(&s, copy).0 > 150.0, "the copy moved: {:?}", pos(&s, copy));
    assert_eq!(s.doc().unwrap().selection.shapes.iter().map(|i| i.0 as u64).collect::<Vec<_>>(), vec![copy], "the copy is selected");
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(count(&s), n);
}

#[test]
fn ctrl_shift_drag_copies_along_one_axis() {
    let (mut s, id) = setup();
    drag(&mut s, (150.0, 150.0), (233.0, 161.0), CTRL_SHIFT);
    let copy = other(&s, id);
    let (x, y) = pos(&s, copy);
    assert!(x > 150.0, "moved across: {x}");
    assert_eq!(y, 100.0, "not down");
}

#[test]
fn alt_drag_moves_without_snapping_and_plain_drag_snaps() {
    let (mut s, id) = setup();
    let n = count(&s);
    drag(&mut s, (150.0, 150.0), (183.0, 150.0), ALT);
    assert_eq!(count(&s), n, "Alt-drag makes no copy");
    assert!((pos(&s, id).0 - 133.0).abs() < 1e-6, "unsnapped: {:?}", pos(&s, id));

    let (mut s, id) = setup();
    drag(&mut s, (150.0, 150.0), (183.0, 150.0), Mods::default());
    let x = pos(&s, id).0;
    assert!(x != 133.0 && (x / 10.0).fract().abs() < 1e-6, "snapped to the grid: {x}");
}

#[test]
fn ctrl_click_without_a_drag_makes_no_copy() {
    let (mut s, id) = setup();
    s.execute("edit.select", &json!({"ids": [id]})).unwrap();
    let n = count(&s);
    let ev = |kind| PointerEvent { kind, x: 150.0, y: 150.0, mods: CTRL, tol: 3.0, pressure: None };
    s.pointer(ev(PointerKind::Down)).unwrap();
    s.pointer(ev(PointerKind::Up)).unwrap();
    assert_eq!(count(&s), n);
    assert!(s.doc().unwrap().selection.shapes.is_empty(), "a Ctrl click still toggles the shape out of the selection");
}

#[test]
fn json_mods_without_copy_or_free_follow_the_windows_keys() {
    let ctrl: Mods = serde_json::from_value(json!({"cmd": true})).unwrap();
    let (mut s, id) = setup();
    let n = count(&s);
    drag(&mut s, (150.0, 150.0), (233.0, 150.0), ctrl);
    assert_eq!(count(&s), n + 1, "cmd copies");

    let alt: Mods = serde_json::from_value(json!({"alt": true})).unwrap();
    let (mut s, id2) = setup();
    drag(&mut s, (150.0, 150.0), (183.0, 150.0), alt);
    assert_eq!(count(&s), n);
    assert!((pos(&s, id2).0 - 133.0).abs() < 1e-6, "alt moves unsnapped: {:?}", pos(&s, id2));

    let explicit: Mods = serde_json::from_value(json!({"cmd": true, "copy": false})).unwrap();
    let (mut s, _) = setup();
    drag(&mut s, (150.0, 150.0), (233.0, 150.0), explicit);
    assert_eq!(count(&s), n, "an explicit copy key wins");
    let _ = id;
}
