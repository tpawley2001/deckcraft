//! Format Shape > Line: arrowhead width and length are set apart (PowerPoint's nine sizes), and
//! Round Dot / Square Dot are the `dot` dash with a round or square cap (from storytold/deckcraft#1436).

use deckcraft_engine::Session;
use deckcraft_model::style::{Dash, Line, LineCap};
use serde_json::json;

fn line_session() -> Session {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    s.execute("shape.insert", &json!({"preset": "line", "rect": [100, 100, 200, 0]})).unwrap();
    s.execute("shape.line", &json!({"head": "oval", "tail": "triangle", "tailSize": "lg"})).unwrap();
    s
}

fn line(s: &Session) -> Line {
    s.doc().unwrap().selected_shapes()[0].line.clone().unwrap()
}

fn ends(s: &Session) -> (Option<(String, String)>, Option<(String, String)>) {
    let l = line(s);
    (l.head.map(|e| (e.w, e.len)), l.tail.map(|e| (e.w, e.len)))
}

fn pair(w: &str, len: &str) -> Option<(String, String)> {
    Some((w.into(), len.into()))
}

#[test]
fn width_and_length_are_set_apart() {
    let mut s = line_session();
    s.execute("shape.line", &json!({"tailWidth": "sm", "tailLength": "med", "headWidth": "lg", "headLength": "huge"})).unwrap();
    assert_eq!(ends(&s), (pair("lg", "med"), pair("sm", "med")), "an unknown length is ignored");
    s.execute("shape.line", &json!({"headLength": "sm"})).unwrap();
    assert_eq!(ends(&s).0, pair("lg", "sm"), "length alone keeps the width");
}

#[test]
fn size_still_sets_both() {
    let mut s = line_session();
    s.execute("shape.line", &json!({"tailWidth": "sm", "tailLength": "lg"})).unwrap();
    s.execute("shape.line", &json!({"tailSize": "med"})).unwrap();
    assert_eq!(ends(&s).1, pair("med", "med"));
}

#[test]
fn width_on_an_end_without_an_arrow_adds_no_arrow() {
    let mut s = line_session();
    s.execute("shape.line", &json!({"head": "none"})).unwrap();
    let _ = s.execute("shape.line", &json!({"headWidth": "lg", "headLength": "lg"}));
    assert!(line(&s).head.is_none());
}

#[test]
fn round_and_square_dot_are_the_dot_dash_with_a_cap() {
    let mut s = line_session();
    s.execute("shape.line", &json!({"dash": "dot", "cap": "round"})).unwrap();
    assert_eq!((line(&s).dash, line(&s).cap), (Some(Dash::Preset { name: "dot".into() }), Some(LineCap::Round)));
    s.execute("shape.line", &json!({"dash": "dot", "cap": "square"})).unwrap();
    assert_eq!((line(&s).dash, line(&s).cap), (Some(Dash::Preset { name: "dot".into() }), Some(LineCap::Square)));
}

#[test]
fn every_preset_dash_is_taken() {
    let mut s = line_session();
    for name in ["solid", "dot", "dash", "lgDash", "dashDot", "lgDashDot", "lgDashDotDot", "sysDash", "sysDot", "sysDashDot", "sysDashDotDot"] {
        s.execute("shape.line", &json!({"dash": name})).unwrap();
        let dash = line(&s).dash;
        assert!(dash == Some(Dash::Preset { name: name.into() }) || (name == "solid" && dash.is_none()), "{name}: {dash:?}");
    }
}
