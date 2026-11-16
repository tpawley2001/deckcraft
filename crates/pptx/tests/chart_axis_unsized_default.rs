//! A chart axis whose own `c:txPr` (ECMA-376 Part 1 §21.2.2.216) gives no size, in a part with no
//! chart-space size (§21.2.2.29), takes PowerPoint's 10 pt default, not another axis's size.
//! Measured on PowerPoint's PDF: value axis `sz="2000"`, unsized category axis -> category labels at
//! half the value labels' height (9.96 vs 20.04 pt).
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

const NS: &str =
    r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

fn tx(sz: &str) -> String {
    format!(r#"<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr {sz} b="1"/></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>"#)
}

/// A line chart: the category axis gets `cat`, the value axis `val`, the chart space `space`.
fn xml(cat: &str, val: &str, space: &str) -> String {
    let pts: String = (0..4).map(|k| format!(r#"<c:pt idx="{k}"><c:v>{}</c:v></c:pt>"#, 14 + k)).collect();
    let cats: String = (0..4).map(|k| format!(r#"<c:pt idx="{k}"><c:v>{}</c:v></c:pt>"#, 1995 + k)).collect();
    format!(
        r#"<c:chartSpace {NS}><c:chart><c:plotArea><c:layout/><c:lineChart><c:grouping val="standard"/><c:ser><c:idx val="0"/><c:order val="0"/><c:cat><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="4"/>{cats}</c:numLit></c:cat><c:val><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="4"/>{pts}</c:numLit></c:val></c:ser><c:marker val="1"/><c:axId val="1"/><c:axId val="2"/></c:lineChart><c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:axPos val="b"/><c:tickLblPos val="nextTo"/>{cat}<c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:axPos val="l"/><c:majorGridlines/><c:tickLblPos val="nextTo"/>{val}<c:crossAx val="1"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/></c:chart>{space}</c:chartSpace>"#
    )
}

#[test]
fn unsized_category_axis_takes_the_10pt_default() {
    let p = with_chart_part(&xml(&tx(""), &tx(r#"sz="2000""#), ""));
    let c = chart(&p);
    assert_eq!(c.val_label_text.size, Some(20.0), "value axis keeps its own size");
    assert_eq!(c.cat_label_text.size, Some(10.0), "category axis: PowerPoint's 10 pt default, not the value axis's 20 pt");
}

#[test]
fn unsized_value_axis_takes_the_10pt_default() {
    let p = with_chart_part(&xml(&tx(r#"sz="1600""#), &tx(""), ""));
    let c = chart(&p);
    assert_eq!(c.cat_label_text.size, Some(16.0));
    assert_eq!(c.val_label_text.size, Some(10.0));
}

#[test]
fn chart_space_size_still_wins_over_the_default() {
    let space = r#"<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1400"/></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>"#;
    let p = with_chart_part(&xml(&tx(""), &tx(r#"sz="2000""#), space));
    let c = chart(&p);
    assert_eq!(c.cat_label_text.size, Some(14.0));
    assert_eq!(c.val_label_text.size, Some(20.0));
}

/// Axes with no `c:txPr` at all, in a part whose legend sets 16 pt: PowerPoint draws the axis
/// labels at its 10 pt default (measured: label text 9.96 pt high on its PDF, three such charts).
#[test]
fn axes_without_text_properties_ignore_the_legend_size() {
    let legend = r#"<c:legend><c:legendPos val="b"/><c:overlay val="0"/><c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1600"/></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr></c:legend><c:plotVisOnly"#;
    let p = with_chart_part(&xml("", "", "").replace("<c:plotVisOnly", legend));
    let c = chart(&p);
    assert_eq!(c.cat_label_text.size, Some(10.0));
    assert_eq!(c.val_label_text.size, Some(10.0));
}

/// Same with only the title sized (`c:title` rich text at 14 pt).
#[test]
fn axes_without_text_properties_ignore_the_title_size() {
    let title = r#"<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1400" b="1"/></a:pPr><a:r><a:rPr lang="en-US" sz="1400"/><a:t>Scores</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title><c:autoTitleDeleted val="0"/><c:plotArea>"#;
    let p = with_chart_part(&xml("", "", "").replacen("<c:plotArea>", title, 1));
    let c = chart(&p);
    assert_eq!(c.cat_label_text.size, Some(10.0));
    assert_eq!(c.val_label_text.size, Some(10.0));
}
