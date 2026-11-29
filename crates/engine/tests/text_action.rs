//! Insert › Action (`shape.action`) on selected text sets the selected runs' Mouse Over or Mouse
//! Click action (`a:hlinkMouseOver` / `a:hlinkClick` on the run), not the shape's; with no text
//! selected it still sets the shape's own (`a:hlinkHover` / `a:hlinkClick` on `p:cNvPr`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use deckcraft_engine::Session;
use deckcraft_model::text::Action;
use serde_json::json;

/// A text box "Go next" with the text being edited and "next" (chars 3..7) selected.
fn selected_next() -> (Session, u64) {
    let mut s = Session::with_new();
    let r = s.execute("shape.insert", &json!({"preset": "rect", "rect": [10, 10, 400, 80], "text": "Go next"})).unwrap();
    let id = r["id"].as_u64().unwrap();
    s.execute("text.edit", &json!({"id": id})).unwrap();
    s.execute("text.select", &json!({"anchor": [0, 3], "caret": [0, 7]})).unwrap();
    (s, id)
}

fn shape(s: &Session, id: u64) -> deckcraft_model::Shape {
    s.doc().unwrap().shape(deckcraft_model::ShapeId(u32::try_from(id).unwrap())).unwrap().clone()
}

/// Each run's text with its hover and click actions.
fn runs(s: &Session, id: u64) -> Vec<(String, Option<Action>, Option<Action>)> {
    let sh = shape(s, id);
    sh.text
        .unwrap()
        .paragraphs
        .iter()
        .flat_map(|p| p.runs.clone())
        .map(|r| (r.text.clone(), r.props.hover.map(|h| h.action), r.props.link.map(|h| h.action)))
        .collect()
}

#[test]
fn mouse_over_on_selected_text_sets_the_runs_hover() {
    let (mut s, id) = selected_next();
    s.execute("shape.action", &json!({"on": "hover", "action": "next"})).unwrap();
    assert_eq!(
        runs(&s, id),
        vec![("Go ".to_string(), None, None), ("next".to_string(), Some(Action::NextSlide), None)],
        "only the selected text gets the mouse-over action"
    );
    let sh = shape(&s, id);
    assert!(sh.hover.is_none() && sh.click.is_none(), "the shape's own actions are untouched");
}

#[test]
fn mouse_click_on_selected_text_sets_the_runs_link() {
    let (mut s, id) = selected_next();
    s.execute("shape.action", &json!({"on": "click", "action": "last"})).unwrap();
    assert_eq!(runs(&s, id), vec![("Go ".to_string(), None, None), ("next".to_string(), None, Some(Action::LastSlide))]);
    assert!(shape(&s, id).click.is_none());
}

#[test]
fn none_on_selected_text_clears_the_runs_action() {
    let (mut s, id) = selected_next();
    s.execute("shape.action", &json!({"on": "hover", "action": "next"})).unwrap();
    s.execute("text.select", &json!({"anchor": [0, 3], "caret": [0, 7]})).unwrap();
    s.execute("shape.action", &json!({"on": "hover", "action": "none"})).unwrap();
    assert!(runs(&s, id).iter().all(|(_, hover, _)| hover.is_none()), "{:?}", runs(&s, id));
}

#[test]
fn with_no_text_selected_the_shape_gets_the_action() {
    let mut s = Session::with_new();
    let r = s.execute("shape.insert", &json!({"preset": "rect", "rect": [10, 10, 400, 80], "text": "Go next"})).unwrap();
    let id = r["id"].as_u64().unwrap();
    s.execute("shape.action", &json!({"id": id, "on": "hover", "action": "next"})).unwrap();
    assert_eq!(shape(&s, id).hover.map(|h| h.action), Some(Action::NextSlide));
    assert!(runs(&s, id).iter().all(|(_, hover, _)| hover.is_none()));
}
