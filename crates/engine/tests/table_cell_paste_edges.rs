//! Additional cell clipboard regressions for merges, overlapping ranges and external text.
use deckcraft_engine::Session;
use deckcraft_model::{ShapeId, ShapeKind, Table};
use serde_json::json;

fn table(s: &mut Session) -> ShapeId {
    let r =
        s.execute("insert.table", &json!({"rows": 2, "cols": 3, "rect": [100, 100, 300, 80], "data": [["a", "b", "c"], ["d", "e", "f"]]})).unwrap();
    ShapeId(serde_json::from_value(r["id"].clone()).unwrap())
}

fn get(s: &Session, id: ShapeId) -> Table {
    let ShapeKind::Table(t) = &s.doc().unwrap().shape(id).unwrap().kind else { panic!("expected table") };
    t.clone()
}

fn select(s: &mut Session, id: ShapeId, from: [usize; 2], to: [usize; 2]) {
    s.execute("table.selectCells", &json!({"id": id, "from": from, "to": to})).unwrap();
}

#[test]
fn overlapping_paste_uses_the_copied_block() {
    let mut s = Session::with_new();
    let id = table(&mut s);
    select(&mut s, id, [0, 0], [1, 1]);
    s.execute("edit.copy", &json!({})).unwrap();
    select(&mut s, id, [0, 1], [0, 1]);
    s.execute("edit.paste", &json!({})).unwrap();
    let t = get(&s, id);
    assert_eq!(t.cell(0, 2).unwrap().text.text(), "b");
    assert_eq!(t.cell(1, 2).unwrap().text.text(), "e");
    assert_eq!(s.doc().unwrap().selection.cells, Some((id, (0, 1), (1, 2))));
}

#[test]
fn merges_copy_to_new_tables_and_leave_destination_merges_intact() {
    let mut s = Session::with_new();
    let src = table(&mut s);
    s.execute("table.merge", &json!({"id": src, "from": [0, 0], "to": [0, 1]})).unwrap();
    select(&mut s, src, [0, 1], [usize::MAX, usize::MAX]);
    s.execute("edit.copy", &json!({})).unwrap();
    let copied = s.clipboard.cells.clone().unwrap();
    assert_eq!((copied.n_rows(), copied.n_cols()), (2, 3));
    s.execute("edit.deselect", &json!({})).unwrap();
    let pasted = s.execute("edit.paste", &json!({})).unwrap();
    let id = ShapeId(serde_json::from_value(pasted["ids"][0].clone()).unwrap());
    assert_eq!(get(&s, id), copied);
    let dst = table(&mut s);
    s.execute("table.merge", &json!({"id": dst, "from": [1, 1], "to": [1, 2]})).unwrap();
    let before = get(&s, dst);
    select(&mut s, dst, [0, 0], [0, 0]);
    s.execute("edit.paste", &json!({})).unwrap();
    let after = get(&s, dst);
    assert_eq!(after.cell(0, 0).unwrap().grid_span, 1);
    assert_eq!(after.cell(1, 1).unwrap().grid_span, 2);
    assert_eq!(after.cell(1, 2), before.cell(1, 2));
}

#[test]
fn external_text_takes_precedence_over_cells() {
    let mut s = Session::with_new();
    let id = table(&mut s);
    select(&mut s, id, [0, 0], [1, 1]);
    s.execute("edit.copy", &json!({})).unwrap();
    s.execute("edit.deselect", &json!({})).unwrap();
    let r = s.execute("edit.paste", &json!({"text": "external words"})).unwrap();
    let id = ShapeId(serde_json::from_value(r["id"].clone()).unwrap());
    let sh = s.doc().unwrap().shape(id).unwrap();
    assert!(!matches!(sh.kind, ShapeKind::Table(_)));
    assert_eq!(sh.text.as_ref().unwrap().text(), "external words");
}

#[test]
fn deleted_source_centres_the_new_table() {
    let mut s = Session::with_new();
    let id = table(&mut s);
    select(&mut s, id, [0, 0], [0, 0]);
    s.execute("edit.cut", &json!({})).unwrap();
    assert_eq!(get(&s, id).cell(0, 0).unwrap().text.text(), "");
    s.execute("edit.deselect", &json!({})).unwrap();
    s.execute("edit.delete", &json!({"ids": [id]})).unwrap();
    let r = s.execute("edit.paste", &json!({})).unwrap();
    let new = ShapeId(serde_json::from_value(r["ids"][0].clone()).unwrap());
    let x = s.doc().unwrap().shape(new).unwrap().xfrm.unwrap();
    let size = s.doc().unwrap().doc.slide_size;
    assert_eq!((x.x, x.y), ((size.width - x.w) / 2.0, (size.height - x.h) / 2.0));
    assert_eq!(get(&s, new).cell(0, 0).unwrap().text.text(), "a");
}

#[test]
fn cell_picture_fills_bring_media_and_remap_colliding_ids() {
    use deckcraft_model::MediaId;
    use deckcraft_model::style::{Fill, PictureFill};

    let mut s = Session::with_new();
    let src = table(&mut s);
    let media = s.edit(|doc, _| Ok(doc.add_media("cell.bin", "application/octet-stream", vec![1, 2, 3]).unwrap())).unwrap();
    s.edit(|doc, sel| {
        let shapes = deckcraft_engine::shapes_mut(doc, sel).unwrap();
        let sh = deckcraft_model::find_shape_mut(shapes, src).unwrap();
        let ShapeKind::Table(t) = &mut sh.kind else { panic!("expected table") };
        t.cell_mut(0, 0).unwrap().fill = Some(Fill::Picture(PictureFill { media, ..Default::default() }));
        Ok(())
    })
    .unwrap();
    select(&mut s, src, [0, 0], [0, 0]);
    s.execute("edit.copy", &json!({})).unwrap();
    assert_eq!(s.clipboard.media.len(), 1);
    let mut dest = deckcraft_model::defaults::new_presentation(None);
    dest.media.push(deckcraft_model::MediaItem {
        id: media,
        name: "different.bin".into(),
        content_type: "application/octet-stream".into(),
        data: std::sync::Arc::new(vec![4, 5, 6]),
        link: None,
    });
    dest.next_id = dest.next_id.max(media.0);
    s.add_document(deckcraft_engine::DocState::new(dest, None, "Destination".into()));
    let dst = table(&mut s);
    select(&mut s, dst, [0, 0], [0, 0]);
    s.execute("edit.paste", &json!({})).unwrap();
    let t = get(&s, dst);
    let Some(Fill::Picture(picture)) = &t.cell(0, 0).unwrap().fill else { panic!("expected picture fill") };
    assert_ne!(picture.media, MediaId(media.0));
    assert_eq!(s.doc().unwrap().doc.media(picture.media).unwrap().data.as_slice(), &[1, 2, 3]);
}
