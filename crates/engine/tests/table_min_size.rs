//! A table column is never narrower than its cells' left + right margins + 2 pt, and a row never
//! shorter than its cells' top + bottom margins + 2 pt (the floor PowerPoint's table model keeps).
use deckcraft_engine::Session;
use deckcraft_model::{ShapeId, ShapeKind, Table};
use serde_json::json;

fn table(s: &mut Session) -> ShapeId {
    let r = s.execute("insert.table", &json!({"rows": 3, "cols": 3, "rect": [100, 100, 300, 150]})).unwrap();
    ShapeId(serde_json::from_value(r["id"].clone()).unwrap())
}

fn get(s: &Session, id: ShapeId) -> Table {
    let ShapeKind::Table(t) = &s.doc().unwrap().shape(id).unwrap().kind else { panic!("expected table") };
    t.clone()
}

#[test]
fn column_keeps_default_margin_floor() {
    let mut s = Session::with_new();
    let id = table(&mut s);
    s.execute("table.columnWidth", &json!({"id": id, "col": 1, "width": 4})).unwrap();
    let w = get(&s, id).cols[1];
    assert!((16.4 - 1e-6..16.5).contains(&w), "column width {w}");
}

#[test]
fn inner_border_keeps_both_columns_above_the_floor() {
    let mut s = Session::with_new();
    let id = table(&mut s);
    let before = get(&s, id).cols;
    s.execute("table.columnWidth", &json!({"id": id, "col": 1, "width": 4, "keepTotal": true})).unwrap();
    let after = get(&s, id).cols;
    assert!(after[1] >= 16.4 - 1e-6 && after[2] >= 16.4 - 1e-6, "{after:?}");
    assert!((after[1] + after[2] - before[1] - before[2]).abs() < 1e-6, "pair total changed: {before:?} -> {after:?}");
}

#[test]
fn column_floor_follows_wide_margins() {
    let mut s = Session::with_new();
    let id = table(&mut s);
    s.execute("table.cellMargins", &json!({"id": id, "left": 20, "right": 20})).unwrap();
    s.execute("table.columnWidth", &json!({"id": id, "col": 1, "width": 4})).unwrap();
    let w = get(&s, id).cols[1];
    assert!(w >= 42.0 - 1e-6, "column width {w}");
}

#[test]
fn zero_margins_allow_a_narrow_column() {
    let mut s = Session::with_new();
    let id = table(&mut s);
    s.execute("table.cellMargins", &json!({"id": id, "preset": "none"})).unwrap();
    s.execute("table.columnWidth", &json!({"id": id, "col": 1, "width": 4})).unwrap();
    assert!((get(&s, id).cols[1] - 4.0).abs() < 1e-6);
}

#[test]
fn widths_above_the_floor_are_kept() {
    let mut s = Session::with_new();
    let id = table(&mut s);
    s.execute("table.columnWidth", &json!({"id": id, "col": 1, "width": 200})).unwrap();
    assert!((get(&s, id).cols[1] - 200.0).abs() < 1e-6);
}

#[test]
fn row_keeps_default_margin_floor() {
    let mut s = Session::with_new();
    let id = table(&mut s);
    s.execute("table.rowHeight", &json!({"id": id, "row": 1, "height": 1})).unwrap();
    let h = get(&s, id).rows[1].height;
    assert!(h >= 9.2 - 1e-6, "row height {h}");
}

#[test]
fn row_floor_follows_tall_margins() {
    let mut s = Session::with_new();
    let id = table(&mut s);
    s.execute("table.cellMargins", &json!({"id": id, "top": 10, "bottom": 10})).unwrap();
    s.execute("table.rowHeight", &json!({"id": id, "row": 1, "height": 1})).unwrap();
    let h = get(&s, id).rows[1].height;
    assert!(h >= 22.0 - 1e-6, "row height {h}");
}
