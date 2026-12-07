//! Review › Compare brings the compared file's comments and replies into the open deck when the
//! compare starts, without duplicating comments the open deck already has.

use deckcraft_engine::Session;
use serde_json::{Value, json};

fn save(s: &mut Session) -> String {
    s.execute("file.saveBytes", &json!({})).unwrap()["data"].as_str().unwrap().to_string()
}

fn compare(s: &mut Session, data: &str) -> Value {
    s.execute("review.compare", &json!({"name": "reviewed.deckcraft", "data": data})).expect("compare")
}

/// (text, reply texts) of slide 0's comments, in order.
fn comments(s: &Session) -> Vec<(String, Vec<String>)> {
    s.doc().unwrap().doc.slides[0].comments.iter().map(|c| (c.text.clone(), c.replies.iter().map(|r| r.text.clone()).collect())).collect()
}

/// The open deck has comment "mine"; the compared file has "mine" plus the reviewer's "theirs".
fn setup() -> (Session, String) {
    let mut s = Session::with_new();
    s.execute("shape.insert", &json!({"preset": "rect", "rect": [100, 100, 100, 50]})).unwrap();
    s.execute("comment.add", &json!({"text": "mine"})).unwrap();
    s.execute("comment.add", &json!({"text": "theirs", "x": 200, "y": 120})).unwrap();
    let reviewed = save(&mut s);
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(comments(&s).len(), 1, "setup: only `mine` in the open deck");
    (s, reviewed)
}

#[test]
fn the_reviewers_comment_is_merged_once() {
    let (mut s, reviewed) = setup();
    let v = compare(&mut s, &reviewed);
    assert_eq!(v["commentsMerged"], 1, "{v}");
    let got = comments(&s);
    let texts: Vec<&str> = got.iter().map(|c| c.0.as_str()).collect();
    assert_eq!(texts, vec!["mine", "theirs"], "`mine` is not duplicated, `theirs` is added");
    let c = &s.doc().unwrap().doc.slides[0].comments[1];
    assert_eq!((c.x, c.y), (200.0, 120.0), "kept where the reviewer put it");
}

#[test]
fn merged_comments_are_not_listed_as_slide_changes() {
    let (mut s, reviewed) = setup();
    let v = compare(&mut s, &reviewed);
    assert_eq!(v["changes"].as_array().map(Vec::len), Some(0), "only comments differed: {v}");
}

#[test]
fn comparing_the_same_file_again_adds_nothing() {
    let (mut s, reviewed) = setup();
    compare(&mut s, &reviewed);
    let v = compare(&mut s, &reviewed);
    assert_eq!(v["commentsMerged"], 0, "{v}");
    assert_eq!(comments(&s).len(), 2);
}

#[test]
fn one_undo_takes_the_merged_comments_back_out() {
    let (mut s, reviewed) = setup();
    compare(&mut s, &reviewed);
    s.execute("edit.undo", &json!({})).unwrap();
    let got = comments(&s);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].0, "mine");
}

#[test]
fn a_reply_on_a_shared_comment_joins_its_thread() {
    let mut s = Session::with_new();
    s.execute("comment.add", &json!({"text": "shared"})).unwrap();
    s.execute("comment.reply", &json!({"index": 0, "text": "agreed"})).unwrap();
    let reviewed = save(&mut s);
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(comments(&s), vec![("shared".to_string(), vec![])], "setup");
    let v = compare(&mut s, &reviewed);
    assert_eq!(v["commentsMerged"], 1, "{v}");
    assert_eq!(comments(&s), vec![("shared".to_string(), vec!["agreed".to_string()])]);
}
