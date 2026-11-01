//! Undo straight after an automatic correction puts back exactly what was typed, as one step.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use deckcraft_engine::Session;
use deckcraft_model::text::Bullet;
use serde_json::json;

/// A session editing an empty text box; returns the box id.
fn editing() -> (Session, u64) {
    let mut s = Session::with_new();
    let r = s.execute("shape.insert", &json!({"preset": "rect", "rect": [10, 10, 400, 80], "text": ""})).unwrap();
    let id = r["id"].as_u64().unwrap();
    s.execute("text.edit", &json!({"id": id})).unwrap();
    s.execute("format.bullets", &json!({"on": false})).unwrap();
    (s, id)
}

fn type_chars(s: &mut Session, text: &str) {
    for c in text.chars() {
        s.execute("text.insert", &json!({"text": c.to_string()})).unwrap();
    }
}

fn text(s: &mut Session, id: u64) -> String {
    s.execute("text.get", &json!({"id": id})).unwrap()["text"].as_str().unwrap().to_string()
}

fn first_paragraph(s: &Session, id: u64) -> deckcraft_model::text::Paragraph {
    let st = s.doc().unwrap();
    let sh = st.shape(deckcraft_model::ShapeId(u32::try_from(id).unwrap())).unwrap();
    sh.text.as_ref().unwrap().paragraphs[0].clone()
}

#[test]
fn undo_puts_back_a_replaced_word() {
    for (typed, corrected) in [("So teh ", "So the "), ("1/2 ", "½ ")] {
        let (mut s, id) = editing();
        type_chars(&mut s, typed);
        assert_eq!(text(&mut s, id), corrected, "{typed:?}");
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(text(&mut s, id), typed, "{typed:?}");
        // Typing goes on after the restored text.
        type_chars(&mut s, "x");
        assert_eq!(text(&mut s, id), format!("{typed}x"), "{typed:?}");
    }
}

#[test]
fn only_the_last_correction_is_undone() {
    let (mut s, id) = editing();
    type_chars(&mut s, "hello world. see ");
    assert_eq!(text(&mut s, id), "Hello world. See ");
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(text(&mut s, id), "Hello world. see ");
}

#[test]
fn second_undo_undoes_typing_and_redo_reapplies_the_correction() {
    let (mut s, id) = editing();
    type_chars(&mut s, "So teh ");
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(text(&mut s, id), "So teh ");
    s.execute("edit.redo", &json!({})).unwrap();
    assert_eq!(text(&mut s, id), "So the ");
    s.execute("edit.undo", &json!({})).unwrap();
    s.execute("edit.undo", &json!({})).unwrap();
    let left = text(&mut s, id);
    assert!(left.len() < "So teh ".len() && "So teh ".starts_with(left.as_str()), "typing undone after the correction: {left:?}");
}

#[test]
fn undo_removes_an_ordinal_superscript() {
    let (mut s, id) = editing();
    type_chars(&mut s, "1st ");
    let sup = |p: &deckcraft_model::text::Paragraph| p.runs.iter().any(|r| r.props.baseline.unwrap_or(0.0) > 0.0);
    assert!(sup(&first_paragraph(&s, id)));
    s.execute("edit.undo", &json!({})).unwrap();
    let p = first_paragraph(&s, id);
    assert_eq!(p.text(), "1st ");
    assert!(!sup(&p));
}

#[test]
fn undo_after_an_automatic_list_puts_back_the_lead() {
    let (mut s, id) = editing();
    type_chars(&mut s, "* ");
    let p = first_paragraph(&s, id);
    assert_eq!((p.text(), p.props.bullet), (String::new(), Some(Bullet::Char { char: "•".into() })));
    s.execute("edit.undo", &json!({})).unwrap();
    let p = first_paragraph(&s, id);
    assert_eq!(p.text(), "* ");
    assert!(!matches!(p.props.bullet, Some(Bullet::Char { .. })), "bullet as before: {:?}", p.props.bullet);
}
