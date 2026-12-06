//! Review › Compare lists each inserted, deleted or changed piece of text inside one text box, and
//! each can be accepted (the compared file's side) or rejected on its own, the rest of the box and
//! its formatting left as they are.

use std::sync::Arc;

use deckcraft_engine::Session;
use deckcraft_model::{Paragraph, Run, TextBody};
use serde_json::{Value, json};

/// Sets shape `id` on slide 1 to `paras`, each a list of (text, bold) runs.
fn set_runs(s: &mut Session, id: u64, paras: &[&[(&str, bool)]]) {
    let doc = Arc::make_mut(&mut s.doc_mut().unwrap().doc);
    let slide = Arc::make_mut(&mut doc.slides[0]);
    let sh = slide.shapes.iter_mut().find(|x| u64::from(x.id.0) == id).expect("shape");
    let mut body = sh.text.clone().unwrap_or_else(|| TextBody::from_text(""));
    body.paragraphs = paras
        .iter()
        .map(|runs| {
            let mut p = Paragraph::new("");
            p.runs = runs
                .iter()
                .map(|(t, b)| {
                    let mut r = Run::new(*t);
                    if *b {
                        r.props.bold = Some(true);
                    }
                    r
                })
                .collect();
            p
        })
        .collect();
    sh.text = Some(body);
}

fn text_of(s: &Session, id: u64) -> String {
    let sh = s.doc().unwrap().doc.slides[0].shapes.iter().find(|x| u64::from(x.id.0) == id).expect("shape");
    sh.text.as_ref().map(TextBody::text).unwrap_or_default()
}

/// Whether the character at `at` (a char index into paragraph `p`) of shape `id` is bold.
fn bold_at(s: &Session, id: u64, p: usize, at: usize) -> bool {
    let sh = s.doc().unwrap().doc.slides[0].shapes.iter().find(|x| u64::from(x.id.0) == id).expect("shape");
    let para = &sh.text.as_ref().expect("text").paragraphs[p];
    let mut n = 0;
    for r in &para.runs {
        let len = r.text.chars().count();
        if at < n + len {
            return r.props.bold == Some(true);
        }
        n += len;
    }
    panic!("no character {at} in paragraph {p}");
}

/// The compared file has `file`, the open deck `deck`, in one rectangle; returns the session (in
/// compare) and the rectangle's id.
fn setup(file: &[&[(&str, bool)]], deck: &[&[(&str, bool)]]) -> (Session, u64) {
    let mut s = Session::with_new();
    let a = s.execute("shape.insert", &json!({"preset": "rect", "rect": [100, 100, 400, 150]})).unwrap()["id"].as_u64().expect("id");
    set_runs(&mut s, a, file);
    let before = s.execute("file.saveBytes", &json!({})).unwrap()["data"].as_str().unwrap().to_string();
    set_runs(&mut s, a, deck);
    s.execute("review.compare", &json!({"name": "before.deckcraft", "data": before})).unwrap();
    (s, a)
}

const FILE: &[&[(&str, bool)]] = &[&[("The", true), (" quick brown fox", false)], &[("Jumps over the dog", false)]];
const DECK: &[&[(&str, bool)]] = &[&[("The", true), (" slow brown fox", false)], &[("Jumps over the lazy dog", false)]];

fn revisions(s: &mut Session) -> Value {
    s.execute("review.revisions", &json!({})).unwrap()
}

fn edits(v: &Value) -> Vec<Value> {
    v["changes"][0]["shapes"][0]["textEdits"].as_array().cloned().unwrap_or_default()
}

fn trimmed(e: &Value, side: &str) -> String {
    e[side].as_str().unwrap_or("").trim().to_string()
}

#[test]
fn a_changed_text_box_lists_each_word_edit() {
    let (mut s, _a) = setup(FILE, DECK);
    let v = revisions(&mut s);
    let shapes = v["changes"][0]["shapes"].as_array().expect("shapes");
    assert_eq!(shapes.len(), 1, "{v}");
    let e = edits(&v);
    assert_eq!(e.len(), 2, "slow->quick and lazy: {v}");
    assert_eq!(e[0]["kind"], "changed");
    assert_eq!(e[0]["paragraph"], 0);
    assert_eq!(trimmed(&e[0], "deck"), "slow");
    assert_eq!(trimmed(&e[0], "file"), "quick");
    assert_eq!(e[1]["kind"], "deleted");
    assert_eq!(e[1]["onlyIn"], "deck");
    assert_eq!(e[1]["paragraph"], 1);
    assert_eq!(trimmed(&e[1], "deck"), "lazy");
    assert_eq!(trimmed(&e[1], "file"), "");
    assert!(e[0]["detail"].as_str().unwrap().contains("quick"), "{v}");
    assert!(e[1]["detail"].as_str().unwrap().contains("lazy"), "{v}");
}

#[test]
fn accepting_one_word_edit_leaves_the_other() {
    let (mut s, a) = setup(FILE, DECK);
    s.execute("review.accept", &json!({"index": 0, "shape": 0, "text": 0})).expect("accept slow->quick");
    assert_eq!(text_of(&s, a), "The quick brown fox\nJumps over the lazy dog");
    let v = revisions(&mut s);
    let e = edits(&v);
    assert_eq!(e.len(), 1, "only lazy is left: {v}");
    assert_eq!(trimmed(&e[0], "deck"), "lazy");
}

#[test]
fn accepting_keeps_the_formatting_around_the_edit() {
    let (mut s, a) = setup(FILE, DECK);
    s.execute("review.accept", &json!({"index": 0, "shape": 0, "text": 0})).expect("accept");
    assert!(bold_at(&s, a, 0, 0), "'The' stays bold");
    assert!(bold_at(&s, a, 0, 2), "'The' stays bold");
    assert!(!bold_at(&s, a, 0, 4), "'quick' takes the file's (not bold) formatting");
    assert!(!bold_at(&s, a, 0, 10), "'brown' unchanged");
}

#[test]
fn a_rejected_word_edit_stays_rejected_when_another_is_accepted() {
    let (mut s, a) = setup(FILE, DECK);
    s.execute("review.reject", &json!({"index": 0, "shape": 0, "text": 0})).expect("reject slow->quick");
    let v = revisions(&mut s);
    let e = edits(&v);
    assert_eq!(e.len(), 1, "{v}");
    assert_eq!(trimmed(&e[0], "deck"), "lazy");
    s.execute("review.accept", &json!({"index": 0, "shape": 0, "text": 0})).expect("accept lazy");
    assert_eq!(text_of(&s, a), "The slow brown fox\nJumps over the dog");
    let v = revisions(&mut s);
    let left = v["changes"].as_array().map(|c| c.len()).unwrap_or(0);
    assert_eq!(left, 0, "every text edit settled and nothing else differs: {v}");
}

#[test]
fn an_inserted_paragraph_is_one_edit_and_accepting_adds_it() {
    let file: &[&[(&str, bool)]] = &[&[("First line", false)], &[("Second line", false)], &[("Added at the end", false)]];
    let deck: &[&[(&str, bool)]] = &[&[("First line", false)], &[("Second line", false)]];
    let (mut s, a) = setup(file, deck);
    let v = revisions(&mut s);
    let e = edits(&v);
    assert_eq!(e.len(), 1, "{v}");
    assert_eq!(e[0]["kind"], "inserted");
    assert_eq!(e[0]["onlyIn"], "file");
    assert_eq!(trimmed(&e[0], "file"), "Added at the end");
    s.execute("review.accept", &json!({"index": 0, "shape": 0, "text": 0})).expect("accept");
    assert_eq!(text_of(&s, a), "First line\nSecond line\nAdded at the end");
    let paras = s.doc().unwrap().doc.slides[0].shapes.iter().find(|x| u64::from(x.id.0) == a).unwrap();
    assert_eq!(paras.text.as_ref().unwrap().paragraphs.len(), 3);
}

#[test]
fn accepting_the_whole_object_still_takes_the_file_text() {
    let (mut s, a) = setup(FILE, DECK);
    s.execute("review.accept", &json!({"index": 0, "shape": 0})).expect("accept whole shape");
    assert_eq!(text_of(&s, a), "The quick brown fox\nJumps over the dog");
}

#[test]
fn one_word_edit_accept_is_one_undo_step() {
    let (mut s, a) = setup(FILE, DECK);
    s.execute("review.accept", &json!({"index": 0, "shape": 0, "text": 1})).expect("accept lazy");
    assert_eq!(text_of(&s, a), "The slow brown fox\nJumps over the dog");
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(text_of(&s, a), "The slow brown fox\nJumps over the lazy dog");
}
