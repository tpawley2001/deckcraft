//! Copied table cells paste as table cells, as in PowerPoint: onto the slide they make a new
//! table of those cells; with cells of a table selected they go into that table from the
//! top-left selected cell. The plain text other apps get stays tab-separated.

use deckcraft_engine::Session;
use deckcraft_model::{ShapeId, ShapeKind, Table};
use serde_json::json;

fn table(s: &mut Session, data: serde_json::Value, rect: [f64; 4]) -> ShapeId {
    let rows = data.as_array().map_or(1, Vec::len);
    let cols = data[0].as_array().map_or(1, Vec::len);
    let r = s.execute("insert.table", &json!({"rows": rows, "cols": cols, "rect": rect, "data": data})).unwrap();
    let id = ShapeId(u32::try_from(r["id"].as_u64().unwrap()).unwrap());
    s.execute("edit.deselect", &json!({})).unwrap();
    id
}

fn table_of(s: &Session, id: ShapeId) -> Table {
    match &s.doc().unwrap().shape(id).unwrap().kind {
        ShapeKind::Table(t) => t.clone(),
        k => panic!("not a table: {k:?}"),
    }
}

fn texts(t: &Table) -> Vec<Vec<String>> {
    t.rows.iter().map(|r| r.cells.iter().map(|c| c.text.text()).collect()).collect()
}

fn tables(s: &Session) -> Vec<ShapeId> {
    s.doc().unwrap().shapes().iter().filter(|sh| matches!(sh.kind, ShapeKind::Table(_))).map(|sh| sh.id).collect()
}

fn copy_block(s: &mut Session, id: ShapeId, from: [usize; 2], to: [usize; 2]) {
    s.execute("table.selectCells", &json!({"id": id, "from": from, "to": to})).unwrap();
    s.execute("edit.copy", &json!({})).unwrap();
}

#[test]
fn copied_cells_paste_onto_the_slide_as_a_new_table() {
    let mut s = Session::with_new();
    let src = table(&mut s, json!([["a", "b", "c"], ["d", "e", "f"], ["g", "h", "i"]]), [100.0, 100.0, 300.0, 120.0]);
    s.execute("table.columnWidth", &json!({"id": src, "col": 1, "width": 150.0})).unwrap();
    s.execute("table.rowHeight", &json!({"id": src, "row": 2, "height": 55.0})).unwrap();
    s.execute("table.selectCells", &json!({"id": src, "from": [1, 1], "to": [1, 1]})).unwrap();
    s.execute("table.cellFill", &json!({"color": "#ff0000"})).unwrap();
    copy_block(&mut s, src, [1, 1], [2, 2]);
    // Other apps still get tab-separated text.
    assert_eq!(s.clipboard.plain, "e\tf\nh\ti");
    s.execute("edit.deselect", &json!({})).unwrap();
    let r = s.execute("edit.paste", &json!({})).unwrap();
    let all = tables(&s);
    assert_eq!(all.len(), 2, "a second table, not a text box: {r}");
    let new = *all.iter().find(|id| **id != src).unwrap();
    assert_eq!(r["ids"], json!([new]));
    assert_eq!(s.doc().unwrap().selection.shapes, vec![new]);
    let t = table_of(&s, new);
    assert_eq!(texts(&t), vec![vec!["e", "f"], vec!["h", "i"]]);
    assert_eq!(t.cols.len(), 2);
    assert!((t.cols[0] - 150.0).abs() < 0.01, "copied column width: {:?}", t.cols);
    assert!((t.rows[1].height - 55.0).abs() < 0.01, "copied row height: {}", t.rows[1].height);
    assert!(t.cell(0, 0).unwrap().fill.is_some(), "the cell keeps its fill");
    assert!(t.cell(1, 1).unwrap().fill.is_none());
    // The source table is untouched.
    assert_eq!(texts(&table_of(&s, src))[1], vec!["d", "e", "f"]);
}

#[test]
fn a_second_paste_on_the_same_slide_offsets_further() {
    let mut s = Session::with_new();
    let src = table(&mut s, json!([["a", "b"], ["c", "d"]]), [100.0, 100.0, 200.0, 80.0]);
    copy_block(&mut s, src, [0, 0], [0, 0]);
    s.execute("edit.deselect", &json!({})).unwrap();
    let off = s.prefs.duplicate_offset;
    let mut xs = vec![];
    for _ in 0..2 {
        let r = s.execute("edit.paste", &json!({})).unwrap();
        let id = ShapeId(u32::try_from(r["ids"][0].as_u64().unwrap()).unwrap());
        let sh = s.doc().unwrap().shape(id).unwrap().clone();
        let ShapeKind::Table(t) = &sh.kind else { panic!("not a table") };
        assert_eq!(texts(t), vec![vec!["a"]], "a 1x1 table");
        let x = sh.xfrm.unwrap();
        xs.push((x.x, x.y));
    }
    assert_eq!(xs, vec![(100.0 + off, 100.0 + off), (100.0 + 2.0 * off, 100.0 + 2.0 * off)]);
}

#[test]
fn copied_cells_paste_into_the_selected_cells_of_a_table() {
    let mut s = Session::with_new();
    let src = table(&mut s, json!([["a", "b"], ["c", "d"]]), [100.0, 100.0, 200.0, 80.0]);
    s.execute("table.selectCells", &json!({"id": src, "from": [0, 0], "to": [0, 0]})).unwrap();
    s.execute("table.cellFill", &json!({"color": "#00ff00"})).unwrap();
    let dst = table(&mut s, json!([["1", "2", "3"], ["4", "5", "6"], ["7", "8", "9"]]), [100.0, 250.0, 300.0, 120.0]);
    let before = table_of(&s, dst);
    copy_block(&mut s, src, [0, 0], [1, 1]);
    s.execute("table.selectCells", &json!({"id": dst, "from": [1, 1], "to": [1, 1]})).unwrap();
    s.execute("edit.paste", &json!({})).unwrap();
    assert_eq!(tables(&s).len(), 2, "no new table");
    let t = table_of(&s, dst);
    assert_eq!(texts(&t), vec![vec!["1", "2", "3"], vec!["4", "a", "b"], vec!["7", "c", "d"]]);
    assert!(t.cell(1, 1).unwrap().fill.is_some(), "the copied fill comes along");
    assert_eq!((t.cols.clone(), t.rows.iter().map(|r| r.height).collect::<Vec<_>>()), (before.cols, before.rows.iter().map(|r| r.height).collect()));
    assert_eq!(s.doc().unwrap().selection.cells, Some((dst, (1, 1), (2, 2))));
    // One undo step puts the cells back.
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(texts(&table_of(&s, dst))[1], vec!["4", "5", "6"]);
}

#[test]
fn cells_past_the_target_edge_are_dropped() {
    let mut s = Session::with_new();
    let src = table(&mut s, json!([["a", "b", "c"], ["d", "e", "f"]]), [100.0, 100.0, 300.0, 80.0]);
    let dst = table(&mut s, json!([["1", "2"], ["3", "4"]]), [100.0, 250.0, 200.0, 80.0]);
    copy_block(&mut s, src, [0, 0], [1, 2]);
    s.execute("table.selectCells", &json!({"id": dst, "from": [1, 1], "to": [1, 1]})).unwrap();
    s.execute("edit.paste", &json!({})).unwrap();
    let t = table_of(&s, dst);
    assert_eq!((t.n_rows(), t.n_cols()), (2, 2), "no rows or columns added");
    assert_eq!(texts(&t), vec![vec!["1", "2"], vec!["3", "a"]]);
    assert_eq!(s.doc().unwrap().selection.cells, Some((dst, (1, 1), (1, 1))));
}

#[test]
fn a_caret_in_a_cell_still_pastes_text() {
    let mut s = Session::with_new();
    let src = table(&mut s, json!([["a", "b"], ["c", "d"]]), [100.0, 100.0, 200.0, 80.0]);
    copy_block(&mut s, src, [0, 0], [0, 1]);
    s.execute("text.edit", &json!({"id": src, "cell": [1, 1]})).unwrap();
    s.execute("edit.paste", &json!({})).unwrap();
    assert_eq!(tables(&s).len(), 1);
    assert!(table_of(&s, src).cell(1, 1).unwrap().text.text().contains('a'));
}

#[test]
fn copying_shapes_after_cells_pastes_shapes() {
    let mut s = Session::with_new();
    let src = table(&mut s, json!([["a", "b"], ["c", "d"]]), [100.0, 100.0, 200.0, 80.0]);
    copy_block(&mut s, src, [0, 0], [1, 1]);
    s.execute("edit.deselect", &json!({})).unwrap();
    s.execute("edit.select", &json!({"ids": [src]})).unwrap();
    s.execute("edit.copy", &json!({})).unwrap();
    s.execute("edit.deselect", &json!({})).unwrap();
    s.execute("edit.paste", &json!({})).unwrap();
    let all = tables(&s);
    assert_eq!(all.len(), 2);
    let new = *all.iter().find(|id| **id != src).unwrap();
    assert_eq!(texts(&table_of(&s, new)), texts(&table_of(&s, src)), "the whole table, not the copied cells");
}
