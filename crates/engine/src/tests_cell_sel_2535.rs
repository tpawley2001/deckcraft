//! A table cell selection belongs to its table: inserting a shape or moving to a new slide ends it,
//! and table commands with no `id` act on the selected table, not a stale one (issue #2535).

use serde_json::json;

use crate::Session;
use deckcraft_model::{ShapeId, ShapeKind};

fn session() -> Session {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    s
}

fn table(s: &mut Session, y: f64) -> ShapeId {
    let r = s.execute("insert.table", &json!({"rows": 2, "cols": 2, "rect": [60.0, y, 300.0, 60.0]})).unwrap();
    ShapeId(u32::try_from(r["id"].as_u64().unwrap()).unwrap())
}

fn style_on(s: &Session, slide: usize, id: ShapeId) -> String {
    let doc = &s.active().unwrap().doc;
    let sh = deckcraft_model::find_shape(&doc.slides[slide].shapes, id).expect("table on slide");
    match &sh.kind {
        ShapeKind::Table(t) => t.style.clone(),
        _ => panic!("not a table"),
    }
}

#[test]
fn table_style_after_select_cells_and_a_new_slide_hits_the_new_table() {
    let mut s = session();
    let a_slide = s.active().unwrap().selection.slide;
    let a = table(&mut s, 280.0);
    s.execute("table.selectCells", &json!({"from": [0, 0], "to": [0, 1]})).unwrap();
    let a_style = style_on(&s, a_slide, a);
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    let b_slide = s.active().unwrap().selection.slide;
    let b = table(&mut s, 100.0);
    s.execute("table.style", &json!({"style": "none"})).expect("table.style targets the inserted table");
    assert_eq!(style_on(&s, b_slide, b), "none");
    assert_eq!(style_on(&s, a_slide, a), a_style, "the first table is untouched");
}

#[test]
fn slide_new_ends_the_cell_selection() {
    let mut s = session();
    table(&mut s, 280.0);
    s.execute("table.selectCells", &json!({"from": [0, 0], "to": [1, 1]})).unwrap();
    assert!(s.active().unwrap().selection.cells.is_some());
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    assert_eq!(s.active().unwrap().selection.cells, None);
}

#[test]
fn inserting_a_shape_ends_the_cell_selection() {
    let mut s = session();
    let slide = s.active().unwrap().selection.slide;
    let a = table(&mut s, 280.0);
    s.execute("table.selectCells", &json!({"from": [0, 0], "to": [0, 1]})).unwrap();
    let a_style = style_on(&s, slide, a);
    s.execute("shape.insert", &json!({"preset": "rect", "rect": [400.0, 100.0, 100.0, 50.0]})).unwrap();
    assert_eq!(s.active().unwrap().selection.cells, None);
    // The rectangle is the selection: a table command with no id must not reach back to table A.
    let _ = s.execute("table.style", &json!({"style": "none"}));
    assert_eq!(style_on(&s, slide, a), a_style);
}

#[test]
fn a_live_cell_selection_still_drives_merge() {
    let mut s = session();
    let slide = s.active().unwrap().selection.slide;
    let a = table(&mut s, 280.0);
    s.execute("table.selectCells", &json!({"from": [0, 0], "to": [0, 1]})).unwrap();
    s.execute("table.merge", &json!({})).expect("merge the selected cells");
    let doc = &s.active().unwrap().doc;
    let sh = deckcraft_model::find_shape(&doc.slides[slide].shapes, a).unwrap();
    let ShapeKind::Table(t) = &sh.kind else { panic!("not a table") };
    assert!(t.rows[0].cells[1].h_merge, "cell (0,1) is merged into (0,0)");
}

#[test]
fn live_cells_needs_the_table_to_be_the_one_selected_shape() {
    let mut sel = crate::Selection { cells: Some((ShapeId(7), (0, 0), (1, 1))), shapes: vec![ShapeId(7)], ..Default::default() };
    assert_eq!(sel.live_cells(), Some((ShapeId(7), (0, 0), (1, 1))));
    sel.shapes = vec![ShapeId(9)];
    assert_eq!(sel.live_cells(), None);
    sel.shapes = vec![ShapeId(7), ShapeId(9)];
    assert_eq!(sel.live_cells(), None);
    sel.shapes.clear();
    assert_eq!(sel.live_cells(), None);
}
