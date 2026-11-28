//! Data labels' own text properties, `c:dLbls/c:txPr` (ECMA-376 Part 1 §21.2.2.49, §21.2.2.216):
//! the series' `c:dLbls`, else the plot group's, read into `Series::label_text`, and written back
//! inside the series' `c:dLbls` (before `c:dLblPos` and the `c:show*` flags) when the chart is
//! rebuilt from the model.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{AxisLabelText, Chart, ChartType};
use deckcraft_model::style::ColorRef;
use deckcraft_model::{LayoutType, Presentation, Rgba, Shape, ShapeId, ShapeKind, defaults};

const SHOW: &str = r#"<c:showLegendKey val="0"/><c:showVal val="1"/><c:showCatName val="0"/><c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/>"#;

/// Red 14 pt bold Arial labels.
const RED_BOLD_14: &str = r#"<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1400" b="1"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:latin typeface="Arial"/></a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>"#;
/// White 9 pt italic labels.
const WHITE_ITALIC_9: &str = r#"<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="900" i="1"><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill></a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>"#;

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

/// A clustered column chart with two series; `ser_dlbls[i]` is series i's `c:dLbls` XML (or empty)
/// and `group_dlbls` the bar group's.
fn column_xml(ser_dlbls: [&str; 2], group_dlbls: &str) -> String {
    let mut sers = String::new();
    for (i, d) in ser_dlbls.iter().enumerate() {
        sers.push_str(&format!(
            r#"<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx><c:v>S{i}</c:v></c:tx>{d}<c:cat><c:strLit><c:ptCount val="2"/><c:pt idx="0"><c:v>A</c:v></c:pt><c:pt idx="1"><c:v>B</c:v></c:pt></c:strLit></c:cat><c:val><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="2"/><c:pt idx="0"><c:v>3</c:v></c:pt><c:pt idx="1"><c:v>5</c:v></c:pt></c:numLit></c:val></c:ser>"#
        ));
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{sers}{group_dlbls}<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:crossAx val="1"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#
    )
}

fn dlbls(tx_pr: &str) -> String {
    format!(r#"<c:dLbls>{tx_pr}<c:dLblPos val="outEnd"/>{SHOW}</c:dLbls>"#)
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

fn label_text(p: &Presentation, series: usize) -> AxisLabelText {
    let chart = p.slides[0]
        .shapes
        .iter()
        .find_map(|s| match &s.kind {
            ShapeKind::Chart(c) => Some(c.as_ref()),
            _ => None,
        })
        .expect("a chart");
    chart.series[series].label_text.clone()
}

fn red_bold_14() -> AxisLabelText {
    AxisLabelText {
        size: Some(14.0),
        bold: Some(true),
        color: Some(ColorRef::rgb(Rgba::rgb(0xFF, 0, 0))),
        typeface: Some("Arial".into()),
        ..Default::default()
    }
}

#[test]
fn series_text_properties_are_read() {
    let d = dlbls(RED_BOLD_14);
    let p = with_chart_part(&column_xml([&d, ""], ""));
    assert_eq!(label_text(&p, 0), red_bold_14());
    // The other series has no labels of its own and the group none either.
    assert_eq!(label_text(&p, 1), AxisLabelText::default());
}

#[test]
fn group_text_properties_apply_to_series_without_their_own() {
    let own = dlbls(WHITE_ITALIC_9);
    let p = with_chart_part(&column_xml([&own, ""], &dlbls(RED_BOLD_14)));
    let white = label_text(&p, 0);
    assert_eq!((white.size, white.italic, white.bold), (Some(9.0), Some(true), None), "{white:?}");
    assert_eq!(white.color, Some(ColorRef::rgb(Rgba::rgb(0xFF, 0xFF, 0xFF))));
    assert_eq!(label_text(&p, 1), red_bold_14(), "series 1 takes the group's c:txPr");
}

#[test]
fn text_properties_are_written_before_the_position_and_flags() {
    let d = dlbls(RED_BOLD_14);
    let p = with_chart_part(&column_xml([&d, ""], ""));
    let xml = saved_chart_xml(&p);
    let start = xml.find("<c:dLbls>").expect("labels written");
    let end = xml[start..].find("</c:dLbls>").expect("closed") + start;
    let lbls = &xml[start..end];
    let tx = lbls.find("<c:txPr>").expect("c:txPr is written");
    for later in ["<c:dLblPos", "<c:showLegendKey", "<c:showVal"] {
        if let Some(at) = lbls.find(later) {
            assert!(tx < at, "c:txPr comes before {later}: {lbls}");
        }
    }
    assert!(lbls.contains(r#"sz="1400""#) && lbls.contains(r#"b="1""#), "{lbls}");
    assert!(lbls.contains(r#"val="FF0000""#) && lbls.contains(r#"typeface="Arial""#), "{lbls}");
    // Round trip.
    let again = deckcraft_pptx::import(&deckcraft_pptx::export(&edited(&p)).expect("export")).expect("import");
    assert_eq!(label_text(&again, 0), red_bold_14());
}

#[test]
fn labels_without_text_properties_write_no_tx_pr() {
    // Guard: default labels stay as they are written today.
    let d = dlbls("");
    let p = with_chart_part(&column_xml([&d, ""], ""));
    let xml = saved_chart_xml(&p);
    let start = xml.find("<c:dLbls>").expect("labels written");
    let end = xml[start..].find("</c:dLbls>").expect("closed") + start;
    assert!(!xml[start..end].contains("<c:txPr>"), "{}", &xml[start..end]);
}
