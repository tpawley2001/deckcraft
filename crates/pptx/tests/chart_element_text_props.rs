//! Text properties of single chart elements from synthetic ECMA-376 chart parts: the legend's own
//! `c:txPr` size (§21.2.2.93, drawn by PowerPoint at that size, not the axes') and an italic title.
#![allow(clippy::unwrap_used, clippy::expect_used)]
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

fn tx(sz: Option<&str>) -> String {
    let sz = sz.map(|v| format!(r#" sz="{v}""#)).unwrap_or_default();
    format!(r#"<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr{sz}/></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>"#)
}

/// A column chart whose axes are 11.97 pt and whose legend carries `legend_sz`, titled `title`.
fn part(legend_sz: Option<&str>, title: &str) -> String {
    let ax = tx(Some("1197"));
    let lg = tx(legend_sz);
    format!(
        r#"<c:chartSpace {NS}><c:chart>{title}<c:autoTitleDeleted val="0"/><c:plotArea><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S1</c:v></c:tx><c:val><c:numLit><c:ptCount val="1"/><c:pt idx="0"><c:v>4</c:v></c:pt></c:numLit></c:val></c:ser><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:delete val="0"/><c:axPos val="b"/>{ax}<c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:delete val="0"/><c:axPos val="l"/>{ax}<c:crossAx val="1"/></c:valAx></c:plotArea><c:legend><c:legendPos val="b"/><c:overlay val="0"/>{lg}</c:legend><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#
    )
}

fn title(i: Option<&str>) -> String {
    let i = i.map(|v| format!(r#" i="{v}""#)).unwrap_or_default();
    format!(
        r#"<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1600" b="0"{i}/></a:pPr><a:r><a:rPr lang="en-US" sz="1600" b="0"{i}/><a:t>Sales</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>"#
    )
}

/// Imports `xml`, changes the chart so the writer rebuilds its part, and imports the result.
fn rebuilt(p: &mut Presentation) -> Presentation {
    if let ShapeKind::Chart(c) = &mut Arc::make_mut(&mut p.slides[0]).shapes[0].kind {
        c.gridlines = !c.gridlines;
    }
    deckcraft_pptx::import(&deckcraft_pptx::export(p).unwrap()).unwrap()
}

#[test]
fn legend_keeps_its_own_size_and_the_axes_keep_theirs() {
    let mut p = with_chart_part(&part(Some("700"), ""));
    let c = chart(&p);
    assert_eq!(c.legend_text_size, Some(7.0), "the legend's own c:txPr size");
    assert_eq!(c.text_size, Some(11.97), "the axes' size is unchanged");
    let back = rebuilt(&mut p);
    assert_eq!(chart(&back).legend_text_size, Some(7.0), "a rebuilt chart part keeps the legend size");
    assert_eq!(chart(&back).text_size, Some(11.97));
}

#[test]
fn larger_legend_size_is_kept_too() {
    let p = with_chart_part(&part(Some("1200"), ""));
    assert_eq!(chart(&p).legend_text_size, Some(12.0));
}

#[test]
fn legend_without_a_size_has_none() {
    let mut p = with_chart_part(&part(None, ""));
    assert_eq!(chart(&p).legend_text_size, None);
    assert_eq!(chart(&p).text_size, Some(11.97));
    let back = rebuilt(&mut p);
    assert_eq!(chart(&back).legend_text_size, None);
}

#[test]
fn italic_title_is_read_and_kept() {
    let mut p = with_chart_part(&part(None, &title(Some("1"))));
    assert_eq!(chart(&p).title_italic, Some(true));
    assert_eq!(chart(&p).title_bold, Some(false));
    let back = rebuilt(&mut p);
    assert_eq!(chart(&back).title_italic, Some(true), "a rebuilt title stays italic");
}

#[test]
fn upright_and_unset_titles() {
    let p = with_chart_part(&part(None, &title(Some("0"))));
    assert_eq!(chart(&p).title_italic, Some(false));
    let p = with_chart_part(&part(None, &title(None)));
    assert_eq!(chart(&p).title_italic, None);
}

#[test]
fn old_deckcraft_json_without_the_fields_loads() {
    let c = Chart::default();
    let json = serde_json::to_value(&c).unwrap();
    assert!(json.get("legendTextSize").is_none() && json.get("titleItalic").is_none());
}
