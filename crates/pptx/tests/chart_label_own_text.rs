//! Per-point data labels with their own text, `c:dLbl/c:tx/c:rich` (ECMA-376 Part 1 §21.2.2.49,
//! §21.2.2.215): read into `PointLabel::text`, written back when the chart is rebuilt from the
//! model, and resolved (fields included) by `PointLabel::resolved_text`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType, LabelFieldValues, LabelPiece, PointLabel};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};

fn chart_deck() -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let mut shape =
        Shape { id: ShapeId(p.alloc_id().expect("id")), name: "Chart".into(), xfrm: Some(Xfrm::new(40.0, 40.0, 480.0, 320.0)), ..Default::default() };
    let mut chart = Chart::sample(ChartType::Scatter);
    chart.title = None;
    shape.kind = ShapeKind::Chart(Box::new(chart));
    slide.shapes.push(shape);
    p.slides.push(Arc::new(slide));
    p
}

fn scatter_xml(dlbls: &str) -> String {
    let pts = |v: [f64; 3]| -> String { v.iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect() };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S</c:v></c:tx>{dlbls}<c:xVal><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="3"/>{x}</c:numLit></c:xVal><c:yVal><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="3"/>{y}</c:numLit></c:yVal></c:ser><c:axId val="1001"/><c:axId val="1002"/></c:scatterChart><c:valAx><c:axId val="1001"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:crossAx val="1002"/></c:valAx><c:valAx><c:axId val="1002"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:crossAx val="1001"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#,
        x = pts([1.0, 2.0, 3.0]),
        y = pts([1.0, 3.0, 2.0])
    )
}

const SHOW: &str = r#"<c:showLegendKey val="0"/><c:showVal val="1"/><c:showCatName val="0"/><c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/>"#;

fn dlbls(points: &str) -> String {
    format!(r#"<c:dLbls>{points}<c:dLblPos val="r"/>{SHOW}</c:dLbls>"#)
}

/// A point label whose `c:rich` body holds `paras` (the inner XML of the `a:p` elements).
fn with_text(idx: usize, paras: &str) -> String {
    format!(r#"<c:dLbl><c:idx val="{idx}"/><c:tx><c:rich><a:bodyPr/><a:lstStyle/>{paras}</c:rich></c:tx><c:dLblPos val="r"/>{SHOW}</c:dLbl>"#)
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

/// The deck with every chart's original XML dropped, so the save rebuilds it from the model.
fn edited(p: &Presentation) -> Presentation {
    let mut p = p.clone();
    let slide = Arc::make_mut(&mut p.slides[0]);
    for s in &mut slide.shapes {
        if let ShapeKind::Chart(c) = &mut s.kind {
            c.raw = None;
        }
    }
    p
}

fn saved_chart_xml(p: &Presentation) -> String {
    let bytes = deckcraft_pptx::export(&edited(p)).expect("export");
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let names: Vec<String> = zip.file_names().map(str::to_string).collect();
    let name = names.iter().find(|n| n.starts_with("ppt/charts/chart") && n.ends_with(".xml") && !n.contains("_rels")).expect("a chart part").clone();
    let mut s = String::new();
    zip.by_name(&name).expect("part").read_to_string(&mut s).expect("read");
    s
}

fn label(p: &Presentation, idx: usize) -> Option<PointLabel> {
    let chart = p.slides[0]
        .shapes
        .iter()
        .find_map(|s| match &s.kind {
            ShapeKind::Chart(c) => Some(c.as_ref()),
            _ => None,
        })
        .expect("a chart");
    chart.series[0].point_labels.iter().find(|(i, _)| *i == idx).map(|(_, l)| l.clone())
}

fn text(s: &str) -> LabelPiece {
    LabelPiece::Text(s.into())
}

fn field(kind: &str, cached: &str) -> LabelPiece {
    LabelPiece::Field { kind: kind.into(), cached: cached.into() }
}

const PARTS: LabelFieldValues<'static> = LabelFieldValues { value: "2.7", category: "Q2", series: "Sales", percent: "40%" };

#[test]
fn plain_text_is_read() {
    let p = with_chart_part(&scatter_xml(&dlbls(&with_text(1, r#"<a:p><a:r><a:rPr lang="en-US"/><a:t>foobar</a:t></a:r></a:p>"#))));
    assert_eq!(label(&p, 1).expect("point 1 has a label").text, vec![text("foobar")]);
}

#[test]
fn fields_runs_and_paragraphs_are_read_in_order() {
    let paras = r#"<a:p><a:fld id="{0A1B2C3D-0000-4000-8000-000000000001}" type="VALUE"><a:rPr lang="ru-RU"/><a:t>[VALUE]</a:t></a:fld><a:r><a:t> mln.</a:t></a:r></a:p><a:p><a:r><a:t>second</a:t></a:r></a:p>"#;
    let p = with_chart_part(&scatter_xml(&dlbls(&with_text(0, paras))));
    assert_eq!(label(&p, 0).expect("label").text, vec![field("VALUE", "[VALUE]"), text(" mln."), text("\n"), text("second")]);
}

#[test]
fn empty_rich_text_counts_as_no_text() {
    let p = with_chart_part(&scatter_xml(&dlbls(&with_text(2, "<a:p/>"))));
    assert!(label(&p, 2).is_none_or(|l| l.text.is_empty()));
}

#[test]
fn own_text_is_written_when_the_chart_is_rebuilt() {
    let paras = r#"<a:p><a:r><a:t>a &amp; b</a:t></a:r><a:fld id="{0A1B2C3D-0000-4000-8000-000000000002}" type="CATEGORYNAME"><a:t>[CATEGORY NAME]</a:t></a:fld></a:p>"#;
    let p = with_chart_part(&scatter_xml(&dlbls(&with_text(1, paras))));
    let xml = saved_chart_xml(&p);
    let start = xml.find("<c:dLbl>").expect("the point label is written");
    let end = xml[start..].find("</c:dLbl>").expect("closed") + start;
    let lbl = &xml[start..end];
    let (idx, tx) = (lbl.find("<c:idx").expect("idx"), lbl.find("<c:tx>").expect("c:tx is written"));
    assert!(idx < tx, "c:tx follows c:idx: {lbl}");
    if let Some(pos) = lbl.find("<c:dLblPos") {
        assert!(tx < pos, "c:tx comes before c:dLblPos: {lbl}");
    }
    assert!(lbl.contains("<c:rich>") && lbl.contains("a &amp; b"), "{lbl}");
    assert!(lbl.contains(r#"type="CATEGORYNAME""#), "{lbl}");
    // Round trip.
    let again = deckcraft_pptx::import(&deckcraft_pptx::export(&edited(&p)).expect("export")).expect("import");
    assert_eq!(label(&again, 1).expect("label survives the save").text, vec![text("a & b"), field("CATEGORYNAME", "[CATEGORY NAME]")]);
}

#[test]
fn labels_without_own_text_write_no_tx() {
    // Guard.
    let p = with_chart_part(&scatter_xml(&dlbls(r#"<c:dLbl><c:idx val="1"/><c:delete val="1"/></c:dLbl>"#)));
    let xml = saved_chart_xml(&p);
    let start = xml.find("<c:dLbls>").expect("labels written");
    let end = xml[start..].find("</c:dLbls>").expect("closed") + start;
    assert!(!xml[start..end].contains("<c:tx>"), "{}", &xml[start..end]);
}

#[test]
fn resolved_text_resolves_fields() {
    let cases: Vec<(Vec<LabelPiece>, Option<&str>)> = vec![
        (vec![], None),
        (vec![text("foobar")], Some("foobar")),
        (vec![field("VALUE", "[VALUE]"), text(" mln.")], Some("2.7 mln.")),
        (vec![field("CATEGORYNAME", "[CATEGORY NAME]"), text(": "), field("SERIESNAME", "[SERIES NAME]")], Some("Q2: Sales")),
        (vec![field("PERCENTAGE", "[PERCENTAGE]")], Some("40%")),
        (vec![field("CELLRANGE", "[CELLRANGE]")], Some("[CELLRANGE]")),
        (vec![field("SOMETHINGNEW", "kept")], Some("kept")),
        (vec![text("a"), text("\n"), text("b")], Some("a\nb")),
    ];
    for (pieces, want) in cases {
        let l = PointLabel { text: pieces.clone(), ..Default::default() };
        assert_eq!(l.resolved_text(&PARTS).as_deref(), want, "{pieces:?}");
    }
}
