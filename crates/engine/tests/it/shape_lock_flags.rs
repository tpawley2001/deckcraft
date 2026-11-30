//! The single DrawingML lock flags (`a:spLocks` noMove, noResize, noRot, noTextEdit, noSelect, ...)
//! each refuse their own edit, as PowerPoint does; the full Lock still refuses everything.

use deckcraft_model::{LockFlags, ShapeId};
use serde_json::json;

use deckcraft_engine::Session;

fn shape(s: &mut Session, rect: [f64; 4]) -> u32 {
    let r = s.execute("shape.insert", &json!({"preset": "rect", "rect": rect, "text": "Logo"})).unwrap();
    u32::try_from(r["id"].as_u64().unwrap()).unwrap()
}

fn set_flags(s: &mut Session, id: u32, flags: LockFlags) {
    let st = s.doc_mut().unwrap();
    let slide = st.selection.slide;
    let doc = std::sync::Arc::make_mut(&mut st.doc);
    let sl = std::sync::Arc::make_mut(&mut doc.slides[slide]);
    sl.shapes.iter_mut().find(|sh| sh.id == ShapeId(id)).unwrap().lock_flags = flags;
}

fn deck(flags: LockFlags) -> (Session, u32) {
    let mut s = Session::with_new();
    let id = shape(&mut s, [100.0, 100.0, 200.0, 100.0]);
    set_flags(&mut s, id, flags);
    s.execute("selection.select", &json!({"ids": [id]})).unwrap();
    (s, id)
}

/// (x, y, w, h, rot) of the shape.
fn geo(s: &Session, id: u32) -> (f64, f64, f64, f64, f64) {
    let x = s.doc().unwrap().shape(ShapeId(id)).unwrap().xfrm.unwrap();
    (x.x, x.y, x.w, x.h, x.rot)
}

#[test]
fn no_move_refuses_move_but_allows_rotate() {
    let (mut s, id) = deck(LockFlags { no_move: true, ..Default::default() });
    let before = geo(&s, id);
    assert!(s.execute("shape.move", &json!({"ids": [id], "dx": 10.0})).is_err());
    assert!(s.execute("shape.move", &json!({"ids": [id], "x": 0.0, "y": 0.0})).is_err());
    assert_eq!(geo(&s, id), before);
    s.execute("shape.rotate", &json!({"ids": [id], "deg": 30.0})).unwrap();
    let after = geo(&s, id);
    assert_eq!((after.0, after.1), (before.0, before.1), "rotating must not move the origin");
    assert!((after.4 - 30.0).abs() < 1e-6);
}

#[test]
fn no_move_resize_keeps_the_origin() {
    let (mut s, id) = deck(LockFlags { no_move: true, ..Default::default() });
    let before = geo(&s, id);
    // Either the resize is refused, or it happens with the top-left kept.
    if s.execute("shape.resize", &json!({"ids": [id], "w": 300.0, "h": 150.0})).is_ok() {
        let after = geo(&s, id);
        assert_eq!((after.0, after.1), (before.0, before.1));
        assert!((after.2 - 300.0).abs() < 1e-6 && (after.3 - 150.0).abs() < 1e-6);
    } else {
        assert_eq!(geo(&s, id), before);
    }
}

#[test]
fn no_resize_refuses_resize_but_allows_move() {
    let (mut s, id) = deck(LockFlags { no_resize: true, ..Default::default() });
    let before = geo(&s, id);
    assert!(s.execute("shape.resize", &json!({"ids": [id], "w": 300.0})).is_err());
    assert!(s.execute("shape.resize", &json!({"ids": [id], "dw": 5.0, "dh": 5.0})).is_err());
    assert!(s.execute("shape.setBounds", &json!({"ids": [id], "x": 100.0, "y": 100.0, "w": 50.0, "h": 50.0})).is_err());
    assert_eq!(geo(&s, id), before);
    s.execute("shape.move", &json!({"ids": [id], "dx": 10.0, "dy": 5.0})).unwrap();
    let after = geo(&s, id);
    assert!((after.0 - (before.0 + 10.0)).abs() < 1e-6 && (after.1 - (before.1 + 5.0)).abs() < 1e-6);
    assert_eq!((after.2, after.3), (before.2, before.3));
}

#[test]
fn no_rot_refuses_rotate_but_allows_move_and_resize() {
    let (mut s, id) = deck(LockFlags { no_rot: true, ..Default::default() });
    assert!(s.execute("shape.rotate", &json!({"ids": [id], "deg": 45.0})).is_err());
    assert!(s.execute("shape.rotate", &json!({"ids": [id], "by": 15.0})).is_err());
    assert!(geo(&s, id).4.abs() < 1e-9);
    s.execute("shape.move", &json!({"ids": [id], "dx": 10.0})).unwrap();
    s.execute("shape.resize", &json!({"ids": [id], "w": 250.0})).unwrap();
    assert!((geo(&s, id).2 - 250.0).abs() < 1e-6);
}

#[test]
fn mixed_targets_leave_out_only_the_refusing_shape() {
    let mut s = Session::with_new();
    let fixed = shape(&mut s, [100.0, 100.0, 100.0, 100.0]);
    let free = shape(&mut s, [300.0, 100.0, 100.0, 100.0]);
    set_flags(&mut s, fixed, LockFlags { no_move: true, ..Default::default() });
    s.execute("shape.move", &json!({"ids": [fixed, free], "dx": 20.0})).unwrap();
    assert!((geo(&s, fixed).0 - 100.0).abs() < 1e-6);
    assert!((geo(&s, free).0 - 320.0).abs() < 1e-6);
}

#[test]
fn no_change_shape_type_refuses_change_shape() {
    let (mut s, id) = deck(LockFlags { no_change_shape_type: true, ..Default::default() });
    let before = s.doc().unwrap().shape(ShapeId(id)).unwrap().geom.clone();
    assert!(s.execute("shape.change", &json!({"ids": [id], "preset": "ellipse"})).is_err());
    assert_eq!(s.doc().unwrap().shape(ShapeId(id)).unwrap().geom, before);
}

#[test]
fn no_text_edit_refuses_text_editing() {
    let (mut s, id) = deck(LockFlags { no_text_edit: true, ..Default::default() });
    assert!(s.execute("text.edit", &json!({"id": id})).is_err());
    assert!(s.doc().unwrap().selection.text.is_none());
    // Moving is still fine.
    s.execute("shape.move", &json!({"ids": [id], "dx": 10.0})).unwrap();
}

#[test]
fn no_select_is_left_out_of_select_all_but_can_be_picked_by_id() {
    let mut s = Session::with_new();
    let hidden_from_clicks = shape(&mut s, [100.0, 100.0, 100.0, 100.0]);
    let normal = shape(&mut s, [300.0, 100.0, 100.0, 100.0]);
    set_flags(&mut s, hidden_from_clicks, LockFlags { no_select: true, ..Default::default() });
    s.execute("edit.selectAll", &json!({})).unwrap();
    let sel = s.doc().unwrap().selection.shapes.clone();
    assert!(sel.contains(&ShapeId(normal)), "{sel:?}");
    assert!(!sel.contains(&ShapeId(hidden_from_clicks)), "{sel:?}");
    s.execute("selection.select", &json!({"ids": [hidden_from_clicks]})).unwrap();
    assert_eq!(s.doc().unwrap().selection.shapes, vec![ShapeId(hidden_from_clicks)]);
}

#[test]
fn full_lock_still_refuses_everything_and_flags_survive_saving() {
    let (mut s, id) = deck(LockFlags { no_text_edit: true, ..Default::default() });
    s.execute("shape.lock", &json!({"ids": [id], "locked": true})).unwrap();
    assert!(s.execute("shape.move", &json!({"ids": [id], "dx": 10.0})).is_err());
    assert!(s.execute("shape.resize", &json!({"ids": [id], "w": 10.0})).is_err());
    assert!(s.execute("shape.rotate", &json!({"ids": [id], "deg": 10.0})).is_err());
    let bytes = deckcraft_pptx::export(&s.doc().unwrap().doc).unwrap();
    let back = deckcraft_pptx::import(&bytes).unwrap();
    let sh = back.slides[0].shapes.iter().find(|sh| sh.id == ShapeId(id)).unwrap();
    assert!(sh.locked && sh.lock_flags.no_text_edit);
}
