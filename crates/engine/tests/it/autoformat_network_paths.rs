//! AutoFormat as you type links network paths (`\\server\share`) and `file://` addresses, as it
//! links web and email addresses.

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

fn paragraph(s: &Session, id: u64) -> Paragraph {
    let st = s.doc().unwrap();
    let sh = st.shape(deckcraft_model::ShapeId(u32::try_from(id).unwrap())).unwrap();
    sh.text.as_ref().unwrap().paragraphs[0].clone()
}

/// (linked text, url) for each link, adjacent runs with the same url joined.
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
fn network_paths_and_file_addresses_become_links() {
    for (word, linked) in [
        (r"\\fileserver\share", r"\\fileserver\share"),
        (r"\\fs01\team\deck.pptx", r"\\fs01\team\deck.pptx"),
        (r"(\\fs01\team).", r"\\fs01\team"),
        ("file:///C:/talks/a.pptx", "file:///C:/talks/a.pptx"),
    ] {
        let (mut s, id) = editing();
        type_chars(&mut s, &format!("see {word} "));
        assert_eq!(links(&paragraph(&s, id)), vec![(linked.to_string(), linked.to_string())], "{word:?}");
    }
}

#[test]
fn incomplete_paths_stay_plain() {
    for word in [r"\\", r"\\server", r"\\server\", r"\\\x", r"\x\y", "file://"] {
        let (mut s, id) = editing();
        type_chars(&mut s, &format!("see {word} "));
        assert!(links(&paragraph(&s, id)).is_empty(), "{word:?} must not be linked");
    }
}

#[test]
fn a_network_link_survives_a_pptx_round_trip() {
    let (mut s, id) = editing();
    type_chars(&mut s, r"see \\fs01\team ");
    let bytes = deckcraft_pptx::export(&s.doc().unwrap().doc).unwrap();
    let back = deckcraft_pptx::import(&bytes).unwrap();
    let found = back
        .slides
        .iter()
        .flat_map(|sl| sl.shapes.iter())
        .any(|sh| sh.text.as_ref().is_some_and(|t| t.paragraphs.iter().any(|p| links(p).iter().any(|(_, u)| u == r"\\fs01\team"))));
    assert!(found, "network link kept after save and reopen (shape {id})");
}
