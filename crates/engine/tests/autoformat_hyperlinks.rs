//! AutoFormat as you type: a typed web or email address becomes a hyperlink when a space follows it.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use deckcraft_engine::Session;
use deckcraft_model::text::{Action, Paragraph};
use serde_json::json;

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

fn first_paragraph(s: &Session, id: u64) -> Paragraph {
    let st = s.doc().unwrap();
    let sh = st.shape(deckcraft_model::ShapeId(u32::try_from(id).unwrap())).unwrap();
    sh.text.as_ref().unwrap().paragraphs[0].clone()
}

/// (linked text, url) for each run that has a link, adjacent runs with the same url joined.
fn links(p: &Paragraph) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for r in &p.runs {
        let Some(l) = &r.props.link else { continue };
        let Action::Url { url } = &l.action else { panic!("not a url link: {:?}", l.action) };
        match out.last_mut() {
            Some((t, u)) if u == url => t.push_str(&r.text),
            _ => out.push((r.text.clone(), url.clone())),
        }
    }
    out
}

#[test]
fn addresses_become_links_when_a_space_follows() {
    for (word, linked, url) in [
        ("https://example.com/a?b=1", "https://example.com/a?b=1", "https://example.com/a?b=1"),
        ("http://example.org", "http://example.org", "http://example.org"),
        ("www.example.com", "www.example.com", "http://www.example.com"),
        ("ftp://files.example.net/f.zip", "ftp://files.example.net/f.zip", "ftp://files.example.net/f.zip"),
        ("mailto:ann@example.com", "mailto:ann@example.com", "mailto:ann@example.com"),
        ("ann@example.com", "ann@example.com", "mailto:ann@example.com"),
        ("www.example.com.", "www.example.com", "http://www.example.com"),
        ("(www.example.com)", "www.example.com", "http://www.example.com"),
    ] {
        let (mut s, id) = editing();
        type_chars(&mut s, &format!("see {word} "));
        assert_eq!(text(&mut s, id), format!("See {word} "), "{word:?}: text unchanged (apart from sentence caps)");
        let p = first_paragraph(&s, id);
        assert_eq!(links(&p), vec![(linked.to_string(), url.to_string())], "{word:?}");
    }
}

#[test]
fn non_addresses_stay_plain() {
    for word in ["www.", "http://", "@example.com", "ann@", "ann@example", "example.com", "1.5"] {
        let (mut s, id) = editing();
        type_chars(&mut s, &format!("{word} "));
        assert!(links(&first_paragraph(&s, id)).is_empty(), "{word:?} must not be linked");
    }
}

#[test]
fn only_whitespace_triggers_and_text_after_is_not_linked() {
    let (mut s, id) = editing();
    type_chars(&mut s, "see www.example.com,");
    assert!(links(&first_paragraph(&s, id)).is_empty(), "punctuation alone does not link");
    type_chars(&mut s, " next");
    let l = links(&first_paragraph(&s, id));
    assert_eq!(l, vec![("www.example.com".to_string(), "http://www.example.com".to_string())]);
}

#[test]
fn undo_removes_the_link_then_the_typing() {
    let (mut s, id) = editing();
    type_chars(&mut s, "see www.example.com ");
    assert_eq!(links(&first_paragraph(&s, id)).len(), 1);
    s.execute("edit.undo", &json!({})).unwrap();
    assert!(links(&first_paragraph(&s, id)).is_empty(), "first undo takes back only the link");
    assert_eq!(text(&mut s, id), "See www.example.com ", "text stays as typed");
    type_chars(&mut s, "x");
    assert_eq!(text(&mut s, id), "See www.example.com x", "caret stayed after the space");
    assert!(links(&first_paragraph(&s, id)).is_empty());
}

#[test]
fn redo_reapplies_the_link() {
    let (mut s, id) = editing();
    type_chars(&mut s, "see www.example.com ");
    s.execute("edit.undo", &json!({})).unwrap();
    s.execute("edit.redo", &json!({})).unwrap();
    assert_eq!(links(&first_paragraph(&s, id)).len(), 1);
}

#[test]
fn the_option_turns_it_off_and_is_reported() {
    let (mut s, id) = editing();
    let r = s.execute("text.autocorrect", &json!({})).unwrap();
    assert_eq!(r["hyperlinks"], json!(true), "on by default");
    let r = s.execute("text.autocorrect", &json!({"hyperlinks": false})).unwrap();
    assert_eq!(r["hyperlinks"], json!(false));
    type_chars(&mut s, "see www.example.com ");
    assert!(links(&first_paragraph(&s, id)).is_empty());
}

#[test]
fn works_with_the_replace_list_switched_off() {
    let (mut s, id) = editing();
    s.execute("text.autocorrect", &json!({"on": false})).unwrap();
    type_chars(&mut s, "see www.example.com ");
    assert_eq!(links(&first_paragraph(&s, id)).len(), 1);
}

#[test]
fn the_link_survives_a_pptx_round_trip() {
    let (mut s, id) = editing();
    type_chars(&mut s, "mail ann@example.com ");
    let bytes = deckcraft_pptx::export(&s.doc().unwrap().doc).expect("export");
    let p = deckcraft_pptx::import(&bytes).expect("import");
    let found = p
        .slides
        .iter()
        .flat_map(|sl| sl.shapes.iter())
        .filter_map(|sh| sh.text.as_ref())
        .any(|t| t.paragraphs.iter().any(|para| links(para) == vec![("ann@example.com".to_string(), "mailto:ann@example.com".to_string())]));
    assert!(found, "linked email kept after save and reopen (shape {id})");
}
