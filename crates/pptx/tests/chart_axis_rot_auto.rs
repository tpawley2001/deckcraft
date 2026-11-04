//! PowerPoint's automatic text angle `rot="-60000000"` on chart axes means no rotation (ECMA-376 Part 1 §21.1.2.1.1).
use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};
use std::io::{Cursor, Read, Write};
use std::sync::Arc;
fn chart_deck() -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let mut shape =
        Shape { id: ShapeId(p.alloc_id().expect("id")), name: "Chart".into(), xfrm: Some(Xfrm::new(40.0, 40.0, 480.0, 320.0)), ..Default::default() };
    let mut chart = Chart::sample(ChartType::Column);
    chart.title = None;
    shape.kind = ShapeKind::Chart(Box::new(chart));
    slide.shapes.push(shape);
    p.slides.push(Arc::new(slide));
    p
}
fn with_chart_part(xml: &str) -> Presentation {
    let bytes = deckcraft_pptx::export(&chart_deck()).expect("export");
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    let mut replaced = false;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("entry");
        let name = entry.name().to_string();
        let mut data = vec![];
        entry.read_to_end(&mut data).expect("read");
        if name.starts_with("ppt/charts/chart") && name.ends_with(".xml") && !name.contains("_rels") {
            data = xml.as_bytes().to_vec();
            replaced = true;
        }
        out.start_file(&name, opts).expect("start");
        out.write_all(&data).expect("write");
    }
    assert!(replaced, "the exported deck has a chart part");
    deckcraft_pptx::import(&out.finish().expect("finish").into_inner()).expect("import")
}

fn chart(p: &Presentation) -> &Chart {
    p.slides[0]
        .shapes
        .iter()
        .find_map(|s| match &s.kind {
            ShapeKind::Chart(c) => Some(c.as_ref()),
            _ => None,
        })
        .unwrap()
}
fn xml(rot: &str) -> String {
    format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart><c:plotArea><c:barChart><c:barDir val="col"/><c:ser><c:idx val="0"/><c:val><c:numLit><c:ptCount val="1"/><c:pt idx="0"><c:v>4</c:v></c:pt></c:numLit></c:val></c:ser><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:txPr><a:bodyPr rot="{rot}" spcFirstLastPara="1" vertOverflow="ellipsis" vert="horz" wrap="square" anchor="ctr" anchorCtr="1"/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1197"/></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr><c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:txPr><a:bodyPr rot="{rot}" spcFirstLastPara="1" vertOverflow="ellipsis" vert="horz" wrap="square" anchor="ctr" anchorCtr="1"/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1197"/></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr><c:crossAx val="1"/></c:valAx></c:plotArea></c:chart></c:chartSpace>"#
    )
}

/// Edits the chart (so the writer rebuilds its XML), saves, and returns the saved chart parts' XML
/// and the reopened deck.
fn save_edited(mut p: Presentation) -> (String, Presentation) {
    if let ShapeKind::Chart(c) = &mut Arc::make_mut(&mut p.slides[0]).shapes[0].kind {
        c.title = Some("Edited".into());
    }
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes.clone())).expect("zip");
    let mut charts = String::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("entry");
        let name = entry.name().to_string();
        if name.starts_with("ppt/charts/chart") && name.ends_with(".xml") {
            entry.read_to_string(&mut charts).expect("read");
        }
    }
    (charts, deckcraft_pptx::import(&bytes).expect("reimport"))
}

#[test]
fn automatic_angle_is_no_rotation() {
    let p = with_chart_part(&xml("-60000000"));
    assert_eq!(chart(&p).cat_label_text.rotation, None, "category labels: automatic angle");
    assert_eq!(chart(&p).val_label_text.rotation, None, "value labels: automatic angle");
}

#[test]
fn automatic_angle_is_not_saved_as_vertical() {
    let (saved, back) = save_edited(with_chart_part(&xml("-60000000")));
    assert!(!saved.contains(r#"rot="-5400000""#), "saved chart turns the labels vertical: {saved}");
    assert_eq!(chart(&back).cat_label_text.rotation, None);
    assert_eq!(chart(&back).val_label_text.rotation, None);
}

#[test]
fn a_real_angle_is_still_read_and_kept() {
    let p = with_chart_part(&xml("-2700000"));
    assert_eq!(chart(&p).cat_label_text.rotation, Some(-45.0));
    let (_, back) = save_edited(p);
    assert_eq!(chart(&back).cat_label_text.rotation, Some(-45.0));
    assert_eq!(chart(&back).val_label_text.rotation, Some(-45.0));
}
