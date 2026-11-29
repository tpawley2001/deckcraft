//! Review › Compare lists each object's change on a changed slide, and each can be accepted (the
//! compared file's side) or rejected on its own while the slide's other objects stay as they are.

use deckcraft_engine::Session;
use serde_json::{Value, json};

/// The open deck has rectangle A moved 40 pt right, rectangle B deleted and a new ellipse C, against
/// the compared file (the deck as it was). Returns the session and the ids of A, B and C.
fn setup() -> (Session, u64, u64, u64) {
    let mut s = Session::with_new();
    let id = |v: Value| v["id"].as_u64().expect("id");
    let a = id(s.execute("shape.insert", &json!({"preset": "rect", "rect": [100, 100, 100, 50]})).unwrap());
    let b = id(s.execute("shape.insert", &json!({"preset": "rect", "rect": [300, 100, 100, 50]})).unwrap());
    let before = s.execute("file.saveBytes", &json!({})).unwrap()["data"].as_str().unwrap().to_string();
    s.execute("shape.move", &json!({"ids": [a], "dx": 40, "dy": 0})).unwrap();
    s.execute("edit.select", &json!({"ids": [b]})).unwrap();
    s.execute("edit.delete", &json!({})).unwrap();
    let c = id(s.execute("shape.insert", &json!({"preset": "ellipse", "rect": [100, 250, 80, 80]})).unwrap());
    s.execute("review.compare", &json!({"name": "before.deckcraft", "data": before})).unwrap();
    (s, a, b, c)
}

fn revisions(s: &mut Session) -> Value {
    s.execute("review.revisions", &json!({})).unwrap()
}

/// Index of the shape change on change 0 whose open or file id is `id`.
fn shape_index(v: &Value, id: u64) -> usize {
    v["changes"][0]["shapes"]
        .as_array()
        .expect("shapes listed")
        .iter()
        .position(|sc| sc["id"].as_u64() == Some(id) || sc["revisedId"].as_u64() == Some(id))
        .unwrap_or_else(|| panic!("no shape change for {id}: {v}"))
}

fn slide_ids(s: &Session) -> Vec<u64> {
    s.doc().unwrap().doc.slides[0].shapes.iter().map(|x| u64::from(x.id.0)).collect()
}

fn x_of(s: &Session, id: u64) -> f64 {
    let sh = s.doc().unwrap().doc.slides[0].shapes.iter().find(|x| u64::from(x.id.0) == id).expect("shape");
    sh.xfrm.as_ref().expect("own box").x
}

#[test]
fn a_changed_slide_lists_each_object_change() {
    let (mut s, a, b, c) = setup();
    let v = revisions(&mut s);
    let changes = v["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 1, "one changed slide: {v}");
    let shapes = changes[0]["shapes"].as_array().expect("shapes");
    assert_eq!(shapes.len(), 3, "{v}");
    let kind = |id| shapes[shape_index(&v, id)]["kind"].as_str().unwrap().to_string();
    assert_eq!(kind(a), "changed");
    assert_eq!(kind(b), "inserted", "B is only in the compared file");
    assert_eq!(kind(c), "deleted", "C is only in the open deck");
    assert!(shapes[shape_index(&v, a)]["details"].to_string().contains("moved"), "{v}");
    assert_eq!(shapes[shape_index(&v, b)]["onlyIn"], "file");
    assert_eq!(shapes[shape_index(&v, c)]["onlyIn"], "deck");
}

#[test]
fn accepting_one_object_change_leaves_the_others() {
    let (mut s, a, b, c) = setup();
    let moved_x = x_of(&s, a);
    let v = revisions(&mut s);
    s.execute("review.accept", &json!({"index": 0, "shape": shape_index(&v, a)})).expect("accept A");
    assert!(x_of(&s, a) < moved_x, "A goes back to the file's place");
    let ids = slide_ids(&s);
    assert!(ids.contains(&c), "C (only in the deck) stays until its own change is accepted");
    assert!(!ids.contains(&b), "B is not brought back by accepting A");
    let v = revisions(&mut s);
    assert_eq!(v["changes"][0]["shapes"].as_array().unwrap().len(), 2, "A's change is gone: {v}");
}

#[test]
fn accepting_inserted_and_deleted_objects() {
    let (mut s, _a, _b, c) = setup();
    let n = slide_ids(&s).len();
    let v = revisions(&mut s);
    let kinds: Vec<String> = v["changes"][0]["shapes"].as_array().unwrap().iter().map(|x| x["kind"].as_str().unwrap().to_string()).collect();
    let ins = kinds.iter().position(|k| k == "inserted").unwrap();
    s.execute("review.accept", &json!({"index": 0, "shape": ins})).expect("accept B");
    assert_eq!(slide_ids(&s).len(), n + 1, "the file's B is added");
    let v = revisions(&mut s);
    s.execute("review.accept", &json!({"index": 0, "shape": shape_index(&v, c)})).expect("accept C's deletion");
    assert!(!slide_ids(&s).contains(&c), "C is removed");
    assert_eq!(slide_ids(&s).len(), n);
}

#[test]
fn an_object_accept_is_one_undo_step() {
    let (mut s, a, _b, _c) = setup();
    let moved_x = x_of(&s, a);
    let v = revisions(&mut s);
    s.execute("review.accept", &json!({"index": 0, "shape": shape_index(&v, a)})).unwrap();
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(x_of(&s, a), moved_x, "undo puts A back where the deck had it");
}

#[test]
fn rejecting_an_object_change_keeps_the_deck_and_drops_it_from_the_list() {
    let (mut s, a, _b, c) = setup();
    let before = slide_ids(&s);
    let moved_x = x_of(&s, a);
    let v = revisions(&mut s);
    s.execute("review.reject", &json!({"index": 0, "shape": shape_index(&v, c)})).expect("reject C");
    assert_eq!(slide_ids(&s), before, "rejecting changes nothing");
    let v = revisions(&mut s);
    assert_eq!(v["changes"][0]["shapes"].as_array().unwrap().len(), 2, "{v}");
    // Still rejected after another object's change is accepted.
    s.execute("review.accept", &json!({"index": 0, "shape": shape_index(&v, a)})).unwrap();
    assert!(x_of(&s, a) < moved_x);
    let v = revisions(&mut s);
    let left = v["changes"][0]["shapes"].as_array().unwrap();
    assert_eq!(left.len(), 1, "only B's change is left: {v}");
    assert_eq!(left[0]["kind"], "inserted");
}

#[test]
fn a_slide_whose_object_changes_are_all_settled_is_no_longer_listed() {
    let (mut s, _a, _b, _c) = setup();
    for _ in 0..3 {
        let v = revisions(&mut s);
        s.execute("review.reject", &json!({"index": 0, "shape": 0})).unwrap_or_else(|e| panic!("{e}: {v}"));
    }
    let v = revisions(&mut s);
    assert!(v["changes"].as_array().unwrap().is_empty(), "{v}");
}

#[test]
fn a_bad_object_index_is_refused() {
    let (mut s, _a, _b, _c) = setup();
    let e = s.execute("review.accept", &json!({"index": 0, "shape": 99})).unwrap_err().to_string();
    assert!(e.contains("no such revision"), "{e}");
}
