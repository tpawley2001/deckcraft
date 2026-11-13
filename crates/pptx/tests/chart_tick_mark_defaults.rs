//! An axis without `c:majorTickMark` / `c:minorTickMark` (ECMA-376 Part 1 §21.2.2.95, §21.2.2.111):
//! PowerPoint draws its major ticks outside and no minor ticks (its PDF of Open XML SDK's
//! `Chart_2D.pptx`: category ticks below the axis only, value ticks left of it only, no minor ticks),
//! not the attribute's schema default `cross`. An element present with a value keeps that value.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{AxisTicks, Chart, ChartType, TickMark};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};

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

const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/>"#;
const TAIL: &str = r#"</c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#;

fn column_xml(ticks: &str) -> String {
    let cats = r#"<c:strLit><c:ptCount val="2"/><c:pt idx="0"><c:v>A</c:v></c:pt><c:pt idx="1"><c:v>B</c:v></c:pt></c:strLit>"#;
    let vals = r#"<c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="2"/><c:pt idx="0"><c:v>2</c:v></c:pt><c:pt idx="1"><c:v>4</c:v></c:pt></c:numLit>"#;
    format!(
        r#"{HEAD}<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S</c:v></c:tx><c:invertIfNegative val="0"/><c:cat>{cats}</c:cat><c:val>{vals}</c:val></c:ser><c:gapWidth val="150"/><c:axId val="1001"/><c:axId val="1002"/></c:barChart><c:catAx><c:axId val="1001"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/>{ticks}<c:tickLblPos val="nextTo"/><c:crossAx val="1002"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/></c:catAx><c:valAx><c:axId val="1002"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:majorGridlines/><c:numFmt formatCode="General" sourceLinked="1"/>{ticks}<c:tickLblPos val="nextTo"/><c:crossAx val="1001"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx>{TAIL}"#
    )
}

fn chart_of(p: &Presentation) -> Chart {
    p.slides[0]
        .shapes
        .iter()
        .find_map(|s| match &s.kind {
            ShapeKind::Chart(c) => Some((**c).clone()),
            _ => None,
        })
        .expect("a chart")
}

#[test]
fn absent_tick_elements_read_as_outside_major_and_no_minor() {
    let c = chart_of(&with_chart_part(&column_xml("")));
    let want = Some(AxisTicks { major: TickMark::Out, minor: TickMark::None });
    assert_eq!(c.cat_ticks, want, "category axis without tick elements");
    assert_eq!(c.val_ticks, want, "value axis without tick elements");
}

#[test]
fn explicit_cross_ticks_are_kept() {
    let c = chart_of(&with_chart_part(&column_xml(r#"<c:majorTickMark val="cross"/><c:minorTickMark val="cross"/>"#)));
    let want = Some(AxisTicks { major: TickMark::Cross, minor: TickMark::Cross });
    assert_eq!((c.cat_ticks, c.val_ticks), (want, want));
}

#[test]
fn absent_ticks_survive_a_round_trip() {
    let p = with_chart_part(&column_xml(""));
    let back = deckcraft_pptx::import(&deckcraft_pptx::export(&p).expect("export")).expect("reimport");
    let want = Some(AxisTicks { major: TickMark::Out, minor: TickMark::None });
    let c = chart_of(&back);
    assert_eq!((c.cat_ticks, c.val_ticks), (want, want));
}
