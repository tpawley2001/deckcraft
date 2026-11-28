//! Copied shapes paste as shapes while a text box is being edited; copied text still goes in at
//! the caret, and nothing lands on the slide while the notes are edited (from storytold/deckcraft#1570).

use deckcraft_engine::Session;
use serde_json::json;

fn shapes(s: &Session) -> usize {
    s.doc().unwrap().current_slide().unwrap().shapes.len()
}

#[test]
fn copied_shapes_paste_as_shapes_while_a_text_box_is_being_edited() {
    let mut s = Session::with_new();
    s.execute("shape.insert", &json!({"preset": "ellipse", "rect": [10, 10, 50, 50]})).unwrap();
    s.execute("edit.copy", &json!({})).unwrap();
    let r = s.execute("insert.textBox", &json!({"text": "Hello"})).unwrap();
    let id = r["id"].as_u64().unwrap();
    s.execute("text.edit", &json!({"id": id})).unwrap();
    let before = shapes(&s);
    s.execute("edit.paste", &json!({})).unwrap();
    assert_eq!(shapes(&s), before + 1);
    assert!(s.doc().unwrap().selection.text.is_none());
}

#[test]
fn copied_shapes_are_not_pasted_while_the_notes_are_being_edited() {
    let mut s = Session::with_new();
    s.execute("shape.insert", &json!({"preset": "ellipse", "rect": [10, 10, 50, 50]})).unwrap();
    s.execute("edit.copy", &json!({})).unwrap();
    s.execute("text.edit", &json!({"notes": true})).unwrap();
    let before = shapes(&s);
    s.execute("edit.paste", &json!({})).unwrap();
    assert_eq!(shapes(&s), before);
    assert!(s.doc().unwrap().selection.text.as_ref().is_some_and(|t| t.notes));
}

#[test]
fn copied_text_still_pastes_at_the_caret() {
    let mut s = Session::with_new();
    let r = s.execute("insert.textBox", &json!({"text": "Hello"})).unwrap();
    let id = r["id"].as_u64().unwrap();
    s.execute("text.edit", &json!({"id": id})).unwrap();
    s.execute("text.selectAll", &json!({})).unwrap();
    s.execute("edit.copy", &json!({})).unwrap();
    let before = shapes(&s);
    s.execute("edit.paste", &json!({})).unwrap();
    assert_eq!(shapes(&s), before, "text pastes into the box, not as a new shape");
    assert!(s.doc().unwrap().selection.text.is_some(), "still editing");
}
