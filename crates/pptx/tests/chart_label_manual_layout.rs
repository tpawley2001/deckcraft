//! Per-point data label `c:dLbl/c:layout/c:manualLayout` (ECMA-376 Part 1 §21.2.2.95; factor mode,
//! the default for data labels) is read into `PointLabel::offset` and written back when the chart
//! is rebuilt from the model.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType, PointLabel};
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

fn moved(idx: usize, layout: &str) -> String {
    format!(r#"<c:dLbl><c:idx val="{idx}"/><c:layout>{layout}</c:layout><c:dLblPos val="r"/>{SHOW}</c:dLbl>"#)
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

fn labels(p: &Presentation) -> Vec<(usize, PointLabel)> {
    chart_of(p).series[0].point_labels.clone()
}

fn offset_of(p: &Presentation, idx: usize) -> Option<[f64; 2]> {
    labels(p).into_iter().find(|(i, _)| *i == idx).and_then(|(_, l)| l.offset)
}

#[test]
fn factor_offsets_are_read() {
    let ml = r#"<c:manualLayout><c:x val="-7.5017590391447772E-2"/><c:y val="0"/></c:manualLayout>"#;
    let p = with_chart_part(&scatter_xml(&dlbls(&moved(1, ml))));
    let o = offset_of(&p, 1).expect("point 1 has an offset");
    assert!((o[0] + 0.075_017_590_391_447_77).abs() < 1e-12 && o[1] == 0.0, "{o:?}");
    assert_eq!(offset_of(&p, 0), None);
}

#[test]
fn explicit_factor_mode_and_a_missing_coordinate_are_read() {
    let ml = r#"<c:manualLayout><c:xMode val="factor"/><c:y val="0.0201"/></c:manualLayout>"#;
    let p = with_chart_part(&scatter_xml(&dlbls(&moved(2, ml))));
    assert_eq!(offset_of(&p, 2), Some([0.0, 0.0201]));
}

#[test]
fn edge_mode_zero_and_invalid_layouts_are_ignored() {
    for ml in [
        r#"<c:manualLayout><c:xMode val="edge"/><c:yMode val="edge"/><c:x val="0.1"/><c:y val="0.1"/></c:manualLayout>"#,
        r#"<c:manualLayout><c:x val="0"/><c:y val="0"/></c:manualLayout>"#,
        r#"<c:manualLayout><c:x val="NaN"/><c:y val="0.1"/></c:manualLayout>"#,
        r#"<c:manualLayout><c:x val="7"/><c:y val="0.1"/></c:manualLayout>"#,
        "",
    ] {
        let p = with_chart_part(&scatter_xml(&dlbls(&moved(1, ml))));
        assert_eq!(offset_of(&p, 1), None, "{ml}");
    }
}

#[test]
fn offsets_are_written_when_the_chart_is_rebuilt() {
    let ml = r#"<c:manualLayout><c:x val="-0.0444"/><c:y val="-0.0602"/></c:manualLayout>"#;
    let p = with_chart_part(&scatter_xml(&dlbls(&moved(1, ml))));
    let xml = saved_chart_xml(&p);
    let start = xml.find("<c:dLbl>").expect("a point label is written");
    let end = xml[start..].find("</c:dLbl>").expect("closed") + start;
    let lbl = &xml[start..end];
    assert!(lbl.contains("<c:manualLayout>"), "{lbl}");
    let (idx, lay) = (lbl.find("<c:idx").expect("idx"), lbl.find("<c:layout>").expect("layout"));
    assert!(idx < lay, "c:layout follows c:idx: {lbl}");
    assert!(!lbl.contains("xMode"), "factor is the default mode: {lbl}");
    // Round trip.
    let again = deckcraft_pptx::import(&deckcraft_pptx::export(&edited(&p)).expect("export")).expect("import");
    let o = offset_of(&again, 1).expect("offset survives the save");
    assert!((o[0] + 0.0444).abs() < 1e-9 && (o[1] + 0.0602).abs() < 1e-9, "{o:?}");
}

#[test]
fn labels_without_offsets_write_no_layout() {
    // Guard.
    let p = with_chart_part(&scatter_xml(&dlbls(r#"<c:dLbl><c:idx val="1"/><c:delete val="1"/></c:dLbl>"#)));
    let xml = saved_chart_xml(&p);
    assert!(!xml.contains("<c:manualLayout>"), "{xml}");
}
