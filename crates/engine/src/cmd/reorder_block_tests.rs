//! `arrange.reorder` with `ids`: several sibling shapes move as one block (the Selection Pane's
//! multi-row drag, issue #2453).

use serde_json::json;

use crate::Session;

/// A blank slide with A, B, C (back to front) and G = group [D, H = group [E, F]] in front.
fn deck() -> (Session, Vec<u32>) {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    let mut ids = vec![];
    for (i, n) in ["A", "B", "C", "D", "E", "F"].iter().enumerate() {
        let x = 20.0 + 110.0 * i as f64;
        let r = s.execute("shape.insert", &json!({"preset": "rect", "rect": [x, 50, 100, 80]})).unwrap();
        let id = r["id"].as_u64().unwrap() as u32;
        s.execute("shape.rename", &json!({"id": id, "name": n})).unwrap();
        ids.push(id);
    }
    let h = s.execute("arrange.group", &json!({"ids": [ids[4], ids[5]]})).unwrap()["id"].as_u64().unwrap() as u32;
    s.execute("shape.rename", &json!({"id": h, "name": "H"})).unwrap();
    let g = s.execute("arrange.group", &json!({"ids": [ids[3], h]})).unwrap()["id"].as_u64().unwrap() as u32;
    s.execute("shape.rename", &json!({"id": g, "name": "G"})).unwrap();
    ids.extend([h, g]);
    (s, ids)
}

fn tree(s: &Session) -> String {
    fn rec(v: &[deckcraft_model::Shape]) -> String {
        v.iter().map(|x| if x.is_group() { format!("{}[{}]", x.name, rec(x.children())) } else { x.name.clone() }).collect::<Vec<_>>().join(" ")
    }
    rec(s.doc().unwrap().shapes())
}

fn undos(s: &Session) -> usize {
    s.doc().unwrap().history.undo.len()
}

#[test]
fn several_siblings_move_as_one_block_keeping_their_order() {
    let (mut s, ids) = deck();
    let (a, b, g) = (ids[0], ids[1], ids[7]);
    let n = undos(&s);
    assert_eq!(s.execute("arrange.reorder", &json!({"ids": [a, b], "index": 99})).unwrap()["index"], 2);
    assert_eq!(tree(&s), "C G[D H[E F]] A B");
    assert_eq!(undos(&s), n + 1, "one undo step");
    // Listed out of order: the block keeps the shapes' own back-to-front order (G is behind B).
    assert_eq!(s.execute("arrange.reorder", &json!({"ids": [b, g], "index": 0})).unwrap()["index"], 0);
    assert_eq!(tree(&s), "G[D H[E F]] B C A");
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(tree(&s), "C G[D H[E F]] A B");
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(tree(&s), "A B C G[D H[E F]]");
}

#[test]
fn a_block_already_in_place_records_nothing() {
    let (mut s, ids) = deck();
    let n = undos(&s);
    assert_eq!(s.execute("arrange.reorder", &json!({"ids": [ids[0], ids[1]], "index": 0})).unwrap()["index"], 0);
    assert_eq!(tree(&s), "A B C G[D H[E F]]");
    assert_eq!(undos(&s), n);
}

#[test]
fn shapes_under_different_parents_are_refused() {
    let (mut s, ids) = deck();
    let n = undos(&s);
    assert!(s.execute("arrange.reorder", &json!({"ids": [ids[0], ids[3]], "index": 0})).is_err());
    assert!(s.execute("arrange.reorder", &json!({"ids": [], "index": 0})).is_err());
    assert!(s.execute("arrange.reorder", &json!({"ids": [ids[0], 4242], "index": 0})).is_err());
    assert_eq!(tree(&s), "A B C G[D H[E F]]");
    assert_eq!(undos(&s), n);
}

#[test]
fn a_block_inside_a_group_stays_in_it() {
    let (mut s, ids) = deck();
    let (d, h) = (ids[3], ids[6]);
    s.execute("arrange.reorder", &json!({"ids": [d, h], "index": 0})).unwrap();
    assert_eq!(tree(&s), "A B C G[D H[E F]]");
    let (e, f) = (ids[4], ids[5]);
    s.execute("arrange.reorder", &json!({"ids": [f], "index": 0})).unwrap();
    assert_eq!(tree(&s), "A B C G[D H[F E]]");
    let _ = e;
}
