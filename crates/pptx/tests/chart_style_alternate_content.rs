//! Office 2010 and later write a chart's style in markup compatibility: `c14:style` (100 + the
//! style) in an `mc:Choice`, `c:style` in its `mc:Fallback`. The reader takes the style from there
//! when the chart space has no direct `c:style`, as PowerPoint does.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_engine::render::{RenderOpts, render_slide};
use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};

fn chart_deck() -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let mut shape =
        Shape { id: ShapeId(p.alloc_id().expect("id")), name: "Bars".into(), xfrm: Some(Xfrm::new(40.0, 40.0, 400.0, 300.0)), ..Default::default() };
    let mut chart = Chart::sample(ChartType::Column);
    chart.title = None;
    shape.kind = ShapeKind::Chart(Box::new(chart));
    slide.shapes.push(shape);
    p.slides.push(Arc::new(slide));
    p
}

/// A clustered column chart without series formatting; `style` goes between `c:roundedCorners`
/// and `c:chart`.
fn chart_xml(style: &str) -> String {
    let pts = |vals: &[&str]| -> String { vals.iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect() };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:date1904 val="0"/><c:lang val="en-US"/><c:roundedCorners val="0"/>{style}<c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>Sales</c:v></c:tx><c:cat><c:strLit><c:ptCount val="4"/>{cats}</c:strLit></c:cat><c:val><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="4"/>{vals}</c:numLit></c:val></c:ser><c:axId val="1001"/><c:axId val="1002"/></c:barChart><c:catAx><c:axId val="1001"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:axPos val="b"/><c:tickLblPos val="nextTo"/><c:crossAx val="1002"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/></c:catAx><c:valAx><c:axId val="1002"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:axPos val="l"/><c:majorGridlines/><c:numFmt formatCode="General" sourceLinked="1"/><c:tickLblPos val="nextTo"/><c:crossAx val="1001"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx></c:plotArea><c:legend><c:legendPos val="r"/></c:legend><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#,
        cats = pts(&["North", "South", "East", "West"]),
        vals = pts(&["4.3", "2.5", "3.5", "4.5"]),
    )
}

/// An `mc:AlternateContent` with `choice` inside its `mc:Choice Requires="c14"` and `fallback`
/// inside its `mc:Fallback`.
fn alternate(choice: &str, fallback: &str) -> String {
    format!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice Requires="c14" xmlns:c14="http://schemas.microsoft.com/office/drawing/2007/8/2/chart">{choice}</mc:Choice><mc:Fallback>{fallback}</mc:Fallback></mc:AlternateContent>"#
    )
}

/// Export the deck, replace its chart part by `xml` and import it again.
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
    let slide = p.slides.first().expect("slide");
    slide
        .shapes
        .iter()
        .find_map(|s| match &s.kind {
            ShapeKind::Chart(c) => Some(c.as_ref()),
            _ => None,
        })
        .expect("chart shape")
}

fn style_of(style: &str) -> u32 {
    chart_of(&with_chart_part(&chart_xml(style))).style
}

#[test]
fn style_resolves_from_direct_choice_or_fallback() {
    let cases: [(String, u32); 8] = [
        (r#"<c:style val="18"/>"#.into(), 18),
        (alternate(r#"<c14:style val="118"/>"#, r#"<c:style val="18"/>"#), 18),
        (alternate(r#"<c14:style val="126"/>"#, r#"<c:style val="18"/>"#), 26),
        (alternate(r#"<c14:other val="1"/>"#, r#"<c:style val="7"/>"#), 7),
        (alternate(r#"<c14:style val="999"/>"#, r#"<c:style val="5"/>"#), 5),
        (alternate(r#"<c14:style val="x"/>"#, r#"<c:style val="0"/>"#), 2),
        (String::new(), 2),
        (format!(r#"<c:style val="3"/>{}"#, alternate(r#"<c14:style val="118"/>"#, r#"<c:style val="18"/>"#)), 3),
    ];
    for (xml, want) in cases {
        assert_eq!(style_of(&xml), want, "chart space content: {xml}");
    }
}

#[test]
fn style_from_alternate_content_draws_like_a_direct_style() {
    let opts = RenderOpts { scale: 2.0, ..Default::default() };
    let direct = with_chart_part(&chart_xml(r#"<c:style val="18"/>"#));
    let wrapped = with_chart_part(&chart_xml(&alternate(r#"<c14:style val="118"/>"#, r#"<c:style val="18"/>"#)));
    let plain = with_chart_part(&chart_xml(""));
    let a = render_slide(&direct, 0, &opts);
    let b = render_slide(&wrapped, 0, &opts);
    assert!(a.pixels == b.pixels, "style 18 in mc:AlternateContent renders as a direct c:style 18");
    assert!(a.pixels != render_slide(&plain, 0, &opts).pixels, "style 18 differs from the default style 2");
}

#[test]
fn unchanged_alternate_content_chart_keeps_its_part() {
    let p = with_chart_part(&chart_xml(&alternate(r#"<c14:style val="118"/>"#, r#"<c:style val="18"/>"#)));
    let back = deckcraft_pptx::import(&deckcraft_pptx::export(&p).expect("export")).expect("import");
    assert_eq!(chart_of(&back).style, 18);
    assert!(chart_of(&back).raw.as_deref().is_some_and(|r| r.contains("c14:style")), "the unchanged chart part is written back as read");
}
