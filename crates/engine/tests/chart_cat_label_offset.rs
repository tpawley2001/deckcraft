//! A category axis' label distance (`c:catAx/c:lblOffset`, ECMA-376 Part 1 §21.2.2.94, a percentage of
//! the default distance) moves the labels away from the axis. Measured from PowerPoint's PDF of two
//! identical column charts with 18 pt labels: at `lblOffset` 420 the labels' ink top is 17.5 pt further
//! below the axis line than at 100.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Shape, ShapeId, ShapeKind, defaults};
use deckcraft_render::RenderOpts;

const SCALE: f64 = 2.0;

/// A one-slide deck whose only shape is a full-slide chart, saved as PPTX.
fn chart_deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let mut shape =
        Shape { id: ShapeId(p.alloc_id().expect("id")), name: "Chart".into(), xfrm: Some(Xfrm::new(0.0, 0.0, 960.0, 540.0)), ..Default::default() };
    shape.kind = ShapeKind::Chart(Box::new(Chart::sample(ChartType::Column)));
    slide.shapes.push(shape);
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

/// A clustered column chart with 18 pt text, red bars, no tick marks and `lbl` inside its category axis.
fn chart_xml(lbl: &str) -> String {
    let lit = |vals: &[&str], num: bool| {
        let tag = if num { "numLit" } else { "strLit" };
        let pts: String = vals.iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect();
        format!(r#"<c:{tag}><c:ptCount val="{}"/>{pts}</c:{tag}>"#, vals.len())
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S</c:v></c:tx><c:spPr><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></c:spPr><c:cat>{cat}</c:cat><c:val>{val}</c:val></c:ser><c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/>{lbl}<c:noMultiLvlLbl val="0"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/><c:axPos val="l"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/><c:crossBetween val="between"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/></c:chart><c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1800"/></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr></c:chartSpace>"#,
        cat = lit(&["Alpha", "Beta", "Gamma"], false),
        val = lit(&["3", "5", "4"], true),
    )
}

/// `bytes` with its first chart part replaced by `xml`.
fn with_chart(bytes: &[u8], xml: &str) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    let mut replaced = false;
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).expect("entry");
        let name = e.name().to_string();
        let mut d = vec![];
        e.read_to_end(&mut d).expect("read");
        if !replaced && name.starts_with("ppt/charts/chart") && name.ends_with(".xml") {
            d = xml.as_bytes().to_vec();
            replaced = true;
        }
        out.start_file(name, opts).expect("start");
        out.write_all(&d).expect("write");
    }
    assert!(replaced, "the deck has a chart part");
    out.finish().expect("finish").into_inner()
}

/// Points from the bottom of the bars (the category axis) down to the top of the label ink.
fn label_gap(lbl: &str) -> f64 {
    let deck = with_chart(&chart_deck(), &chart_xml(lbl));
    let p = deckcraft_pptx::import(&deck).expect("import");
    let img = deckcraft_render::render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let (w, h) = (img.width, img.height);
    let red = |x: u32, y: u32| {
        let q = img.pixel(x, y);
        q[0] > 200 && q[1] < 80 && q[2] < 80
    };
    let dark = |x: u32, y: u32| {
        let q = img.pixel(x, y);
        q[0].max(q[1]).max(q[2]) < 110
    };
    let bars_bottom = (0..h).rev().find(|&y| (0..w).any(|x| red(x, y))).expect("bars are drawn");
    let ink_top = (bars_bottom + 1..h).find(|&y| (0..w).any(|x| dark(x, y))).expect("labels are drawn below the bars");
    f64::from(ink_top - bars_bottom) / SCALE
}

#[test]
fn offset_420_draws_labels_17_5_pt_further_from_the_axis() {
    let near = label_gap(r#"<c:lblOffset val="100"/>"#);
    let far = label_gap(r#"<c:lblOffset val="420"/>"#);
    assert!((far - near - 17.5).abs() <= 1.5, "PowerPoint: +17.5 pt; ours {near:.1} pt at 100, {far:.1} pt at 420");
}

#[test]
fn absent_offset_draws_like_100() {
    let absent = label_gap("");
    let hundred = label_gap(r#"<c:lblOffset val="100"/>"#);
    assert!((absent - hundred).abs() <= 0.5, "absent {absent:.1} pt vs 100 {hundred:.1} pt");
}

#[test]
fn offset_0_draws_labels_at_the_axis() {
    let zero = label_gap(r#"<c:lblOffset val="0"/>"#);
    let hundred = label_gap(r#"<c:lblOffset val="100"/>"#);
    assert!(zero < hundred, "lblOffset 0 is closer than 100: {zero:.1} vs {hundred:.1} pt");
}
