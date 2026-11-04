//! Axis tick text properties from synthetic ECMA-376 chart parts.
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
fn xml(rot: Option<&str>) -> String {
    let rot = rot.map(|v| format!(r#" rot="{v}""#)).unwrap_or_default();
    format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart><c:plotArea><c:barChart><c:barDir val="col"/><c:ser><c:idx val="0"/><c:val><c:numLit><c:ptCount val="1"/><c:pt idx="0"><c:v>4</c:v></c:pt></c:numLit></c:val></c:ser><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:txPr><a:bodyPr{rot}/><a:p><a:pPr><a:defRPr sz="799" b="1" i="1"><a:solidFill><a:srgbClr val="000000"/></a:solidFill><a:latin typeface="Arial"/></a:defRPr></a:pPr></a:p></c:txPr><c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:txPr><a:bodyPr rot="0"/><a:p><a:pPr><a:defRPr sz="1200" b="0" i="0"><a:solidFill><a:srgbClr val="000000"/></a:solidFill><a:latin typeface="Liberation Serif"/></a:defRPr></a:pPr></a:p></c:txPr><c:crossAx val="1"/></c:valAx></c:plotArea></c:chart></c:chartSpace>"#
    )
}
#[test]
fn reads_and_rebuilds_axis_text_properties() {
    for (rot, want) in [
        (Some("-2700000"), Some(-45.0)),
        (Some("-5400000"), Some(-90.0)),
        (Some("2700000"), Some(45.0)),
        (Some("0"), Some(0.0)),
        (Some("9999999"), Some(90.0)),
        (Some("-9999999"), Some(-90.0)),
        (None, None),
        (Some("NaN"), None),
    ] {
        let mut p = with_chart_part(&xml(rot));
        let c = chart(&p);
        assert_eq!(c.cat_label_text.rotation, want);
        assert_eq!(c.cat_label_text.bold, Some(true));
        assert_eq!(c.cat_label_text.italic, Some(true));
        assert_eq!(c.cat_label_text.typeface.as_deref(), Some("Arial"));
        assert_eq!(c.cat_label_text.size, Some(7.99));
        assert_eq!(c.val_label_text.rotation, Some(0.0));
        assert_eq!(c.val_label_text.bold, Some(false));
        assert_eq!(c.val_label_text.italic, Some(false));
        assert_eq!(c.val_label_text.typeface.as_deref(), Some("Liberation Serif"));
        let expected = (c.cat_label_text.clone(), c.val_label_text.clone());
        // Changing the chart forces the writer to rebuild its XML rather than retain the part.
        if let ShapeKind::Chart(c) = &mut Arc::make_mut(&mut p.slides[0]).shapes[0].kind {
            c.title = Some("Edited".into());
        }
        let back = deckcraft_pptx::import(&deckcraft_pptx::export(&p).unwrap()).unwrap();
        assert_eq!((&chart(&back).cat_label_text, &chart(&back).val_label_text), (&expected.0, &expected.1));
    }
}

#[test]
fn missing_run_properties_keep_defaults() {
    let source = xml(None).replace(" b=\"1\" i=\"1\"", "").replace("<a:latin typeface=\"Arial\"/>", "");
    let mut p = with_chart_part(&source);
    assert_eq!(chart(&p).cat_label_text.bold, None);
    assert_eq!(chart(&p).cat_label_text.italic, None);
    assert_eq!(chart(&p).cat_label_text.typeface, None);
    if let ShapeKind::Chart(c) = &mut Arc::make_mut(&mut p.slides[0]).shapes[0].kind {
        c.title = Some("Edited".into());
    }
    let back = deckcraft_pptx::import(&deckcraft_pptx::export(&p).unwrap()).unwrap();
    assert_eq!(chart(&back).cat_label_text, chart(&p).cat_label_text);
}

#[test]
fn native_chart_omits_default_axis_text() {
    let c = Chart::default();
    let json = serde_json::to_value(&c).unwrap();
    assert!(json.get("catLabelText").is_none());
    assert!(json.get("valLabelText").is_none());
    let back: Chart = serde_json::from_value(json).unwrap();
    assert_eq!(back.cat_label_text, c.cat_label_text);
    assert_eq!(back.val_label_text, c.val_label_text);
}
