//! Canvas side of the single DrawingML lock flags: each hides its own handle or gesture.

use serde_json::json;

use crate::Session;
use crate::tools::{self, Hit, Mods, PointerEvent, PointerKind};
use deckcraft_geom::Point;
use deckcraft_model::{LockFlags, ShapeId};

fn tev(kind: PointerKind, x: f64, y: f64) -> PointerEvent {
    PointerEvent { kind, x, y, mods: Mods::default(), tol: 3.0, pressure: None }
}

/// A blank slide: no placeholders under the clicks.
fn session() -> Session {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    s
}

fn shape(s: &mut Session, preset: &str, rect: [f64; 4]) -> ShapeId {
    let r = s.execute("shape.insert", &json!({"preset": preset, "rect": rect})).unwrap();
    ShapeId(u32::try_from(r["id"].as_u64().unwrap()).unwrap())
}

fn set_flags(s: &mut Session, id: ShapeId, flags: LockFlags) {
    let st = s.doc_mut().unwrap();
    let slide = st.selection.slide;
    let doc = std::sync::Arc::make_mut(&mut st.doc);
    let sl = std::sync::Arc::make_mut(&mut doc.slides[slide]);
    sl.shapes.iter_mut().find(|sh| sh.id == id).unwrap().lock_flags = flags;
}

fn drag(s: &mut Session, from: Point, to: Point) {
    s.pointer(tev(PointerKind::Down, from.x, from.y)).unwrap();
    s.pointer(tev(PointerKind::Drag, to.x, to.y)).unwrap();
    s.pointer(tev(PointerKind::Up, to.x, to.y)).unwrap();
}

fn xfrm(s: &Session, id: ShapeId) -> deckcraft_geom::Xfrm {
    s.doc().unwrap().shape(id).unwrap().xfrm.unwrap()
}

#[test]
fn each_flag_hides_its_own_handles() {
    let mut s = session();
    let id = shape(&mut s, "roundRect", [100.0, 100.0, 200.0, 100.0]);
    s.execute("selection.select", &json!({"ids": [id.0]})).unwrap();
    let x = xfrm(&s, id);
    let (pts, rot) = tools::box_handles(&x);
    let corner = pts[4];
    let adjust = x.affine() * deckcraft_render::shape_geometry(s.doc().unwrap().shape(id).unwrap(), x.w, x.h).handles[0].pos;
    let is_rotate = |s: &Session| matches!(s.hit_test(rot, 3.0), Some(Hit::Rotate { .. }));
    let is_resize = |s: &Session| matches!(s.hit_test(corner, 3.0), Some(Hit::Resize { .. }));
    let is_adjust = |s: &Session| matches!(s.hit_test(adjust, 3.0), Some(Hit::Adjust { .. }));
    assert!(is_rotate(&s) && is_resize(&s) && is_adjust(&s));
    set_flags(&mut s, id, LockFlags { no_rot: true, ..Default::default() });
    assert!(!is_rotate(&s) && is_resize(&s) && is_adjust(&s));
    set_flags(&mut s, id, LockFlags { no_resize: true, ..Default::default() });
    assert!(is_rotate(&s) && !is_resize(&s) && is_adjust(&s));
    set_flags(&mut s, id, LockFlags { no_adjust_handles: true, ..Default::default() });
    assert!(is_rotate(&s) && is_resize(&s) && !is_adjust(&s));
}

#[test]
fn body_drag_leaves_an_unmovable_shape_in_place() {
    let mut s = session();
    let id = shape(&mut s, "rect", [100.0, 100.0, 200.0, 100.0]);
    set_flags(&mut s, id, LockFlags { no_move: true, ..Default::default() });
    s.execute("edit.deselect", &json!({})).unwrap();
    let before = xfrm(&s, id);
    drag(&mut s, Point::new(200.0, 150.0), Point::new(260.0, 190.0));
    assert_eq!(s.doc().unwrap().selection.shapes, vec![id], "the click still selects it");
    assert_eq!(xfrm(&s, id), before);
}

#[test]
fn sizing_an_unmovable_shape_from_its_top_left_handle_keeps_the_origin() {
    let mut s = session();
    let id = shape(&mut s, "rect", [100.0, 100.0, 200.0, 100.0]);
    set_flags(&mut s, id, LockFlags { no_move: true, ..Default::default() });
    s.execute("selection.select", &json!({"ids": [id.0]})).unwrap();
    let before = xfrm(&s, id);
    let (pts, _) = tools::box_handles(&before);
    drag(&mut s, pts[0], pts[0] + deckcraft_geom::Vec2::new(-30.0, -20.0));
    let after = xfrm(&s, id);
    assert_eq!((after.x, after.y), (before.x, before.y));
    assert!(after.w > before.w, "the drag still sizes it: {after:?}");
}

#[test]
fn clicks_and_marquee_pass_over_an_unselectable_shape() {
    let mut s = session();
    let under = shape(&mut s, "rect", [100.0, 100.0, 200.0, 200.0]);
    let over = shape(&mut s, "rect", [150.0, 150.0, 100.0, 100.0]);
    set_flags(&mut s, over, LockFlags { no_select: true, ..Default::default() });
    s.execute("edit.deselect", &json!({})).unwrap();
    let p = Point::new(200.0, 200.0);
    assert!(matches!(s.hit_test(p, 3.0), Some(Hit::Shape { id, .. }) if id == under));
    s.execute("edit.deselect", &json!({})).unwrap();
    drag(&mut s, Point::new(50.0, 50.0), Point::new(350.0, 350.0));
    assert_eq!(s.doc().unwrap().selection.shapes, vec![under]);
}

#[test]
fn a_click_on_a_text_locked_box_selects_it_without_a_caret() {
    let mut s = session();
    let r = s.execute("insert.textBox", &json!({"rect": [100.0, 100.0, 200.0, 100.0], "text": "Logo"})).unwrap();
    let id = ShapeId(u32::try_from(r["id"].as_u64().unwrap()).unwrap());
    set_flags(&mut s, id, LockFlags { no_text_edit: true, ..Default::default() });
    s.execute("edit.deselect", &json!({})).unwrap();
    for kind in [PointerKind::Down, PointerKind::Up] {
        s.pointer(tev(kind, 200.0, 114.0)).unwrap();
    }
    let st = s.doc().unwrap();
    assert_eq!(st.selection.shapes, vec![id]);
    assert!(st.selection.text.is_none());
}
