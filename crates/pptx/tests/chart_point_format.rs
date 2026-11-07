//! A cached chart value may carry its own number format (`c:pt/@formatCode`, ECMA-376 Part 1 §21.2.2.150),
//! overriding the cache's `c:formatCode` for that point. PowerPoint labels that point in its own format:
//! observed on its PDF of a bar chart whose cache is `General` with point 2 `formatCode="0.0"` value 9.0:
//! the labels read 7.8, 8.9 and 9.0.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};

const AXES: &str = r#"<c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:tickLblPos val="nextTo"/><c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/><c:crossBetween val="between"/></c:valAx>"#;

/// A clustered bar chart, one series 7.8 / 8.9 / 9.0 with point 2 formatted "0.0", values shown;
/// `label_fmt` adds a series `c:dLbls/c:numFmt` with that code (not source linked).
fn part(label_fmt: Option<&str>) -> String {
    let fmt = label_fmt.map(|f| format!(r#"<c:numFmt formatCode="{f}" sourceLinked="0"/>"#)).unwrap_or_default();
    let dlbls = format!(
        r#"<c:dLbls>{fmt}<c:showLegendKey val="0"/><c:showVal val="1"/><c:showCatName val="0"/><c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/></c:dLbls>"#
    );
    let cat = r#"<c:cat><c:strRef><c:f>Sheet1!$A$2:$A$4</c:f><c:strCache><c:ptCount val="3"/><c:pt idx="0"><c:v>Foo</c:v></c:pt><c:pt idx="1"><c:v>Bar</c:v></c:pt><c:pt idx="2"><c:v>Baz</c:v></c:pt></c:strCache></c:strRef></c:cat>"#;
    let val = r#"<c:val><c:numRef><c:f>Sheet1!$B$2:$B$4</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="3"/><c:pt idx="0"><c:v>7.8</c:v></c:pt><c:pt idx="1"><c:v>8.9</c:v></c:pt><c:pt idx="2" formatCode="0.0"><c:v>9.0</c:v></c:pt></c:numCache></c:numRef></c:val>"#;
    let ser = format!(r#"<c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>Series 1</c:v></c:tx>{dlbls}{cat}{val}</c:ser>"#);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:barChart><c:barDir val="bar"/><c:grouping val="clustered"/><c:varyColors val="0"/>{ser}<c:gapWidth val="150"/>{AXES}</c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#
    )
}

fn labels(p: &Presentation) -> Vec<String> {
    let c = chart_of(p);
    let s = &c.series[0];
    s.values.iter().enumerate().map(|(i, v)| c.point_data_label(s, i, v.expect("value"))).collect()
}

#[test]
fn point_format_is_read() {
    let p = with_chart_part(&part(None));
    let s = &chart_of(&p).series[0];
    assert_eq!(s.point_formats, vec![(2, "0.0".to_string())]);
    assert_eq!(labels(&p), ["7.8", "8.9", "9.0"]);
}

#[test]
fn explicit_label_format_wins() {
    let p = with_chart_part(&part(Some("0.00")));
    assert_eq!(labels(&p), ["7.80", "8.90", "9.00"]);
}

#[test]
fn point_format_round_trips() {
    let p = with_chart_part(&part(None));
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut found = false;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("entry");
        let name = entry.name().to_string();
        if name.starts_with("ppt/charts/chart") && name.ends_with(".xml") && !name.contains("_rels") {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).expect("read");
            assert!(xml.contains(r#"<c:pt idx="2" formatCode="0.0">"#), "saved chart part lost the point format: {xml}");
            found = true;
        }
    }
    assert!(found, "no chart part saved");
    // Reopened, the label is still 9.0.
    let again = deckcraft_pptx::import(&deckcraft_pptx::export(&p).expect("export")).expect("import");
    assert_eq!(labels(&again), ["7.8", "8.9", "9.0"]);
}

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

/// Export the sample deck, replace its chart part by `xml` and import it again.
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

fn chart_of(p: &Presentation) -> &Chart {
    p.slides[0]
        .shapes
        .iter()
        .find_map(|s| match &s.kind {
            ShapeKind::Chart(c) => Some(c.as_ref()),
            _ => None,
        })
        .expect("a chart")
}
