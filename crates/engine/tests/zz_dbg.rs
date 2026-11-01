use deckcraft_engine::Session;
use serde_json::json;
#[test]
fn dbg() {
    let mut s = Session::with_new();
    let r = s.execute("shape.insert", &json!({"preset": "rect", "rect": [10, 10, 400, 80], "text": ""})).unwrap();
    let id = r["id"].as_u64().unwrap();
    s.execute("text.edit", &json!({"id": id})).unwrap();
    s.execute("format.bullets", &json!({"on": false})).unwrap();
    for c in "So teh ".chars() {
        s.execute("text.insert", &json!({"text": c.to_string()})).unwrap();
    }
    let st = s.doc().unwrap();
    let e = st.history.undo.last().unwrap();
    let sh = deckcraft_model::find_shape(&e.doc.slides[0].shapes, deckcraft_model::ShapeId(id as u32)).unwrap();
    let p = &sh.text.as_ref().unwrap().paragraphs[0];
    eprintln!("undo runs={:?}", p.runs.iter().map(|r| (&r.text, &r.props)).collect::<Vec<_>>());
    s.execute("edit.undo", &json!({})).unwrap();
    let st = s.doc().unwrap();
    let sh = st.shape(deckcraft_model::ShapeId(id as u32)).unwrap();
    let p = &sh.text.as_ref().unwrap().paragraphs[0];
    eprintln!("after runs={:?}", p.runs.iter().map(|r| (&r.text, &r.props)).collect::<Vec<_>>());
    eprintln!("labels={:?}", st.history.undo.iter().map(|e| e.label.clone()).collect::<Vec<_>>());
    eprintln!("get={:?}", s.execute("text.get", &json!({"id": id})).unwrap());
}
