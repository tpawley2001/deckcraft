//! An automatic chart title (`c:chart/c:title` with no `c:tx`, ECMA-376 Part 1 §21.2.2.210) shows
//! the series name when the chart has one series, as PowerPoint draws it (python-pptx's
//! `cht-chart-type` deck: a pie with series "Sales" is titled "Sales", a one-series line chart
//! "Series 1"), and "Chart Title" otherwise.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};

const EMPTY_TITLE: &str = r#"<c:title><c:layout/><c:overlay val="0"/></c:title>"#;
const VAL: &str = r#"<c:val><c:numLit><c:ptCount val="2"/><c:pt idx="0"><c:v>3</c:v></c:pt><c:pt idx="1"><c:v>5</c:v></c:pt></c:numLit></c:val>"#;

fn part(title: &str, deleted: &str, plot: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:chart>{title}<c:autoTitleDeleted val="{deleted}"/><c:plotArea><c:layout/>{plot}</c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#
    )
}

fn pie(name: &str) -> String {
    format!(
        r#"<c:pieChart><c:varyColors val="1"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:strRef><c:f>Sheet1!$B$1</c:f><c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>{name}</c:v></c:pt></c:strCache></c:strRef></c:tx>{VAL}</c:ser><c:firstSliceAng val="0"/></c:pieChart>"#
    )
}

fn series(i: usize, name: &str) -> String {
    format!(r#"<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx><c:v>{name}</c:v></c:tx>{VAL}</c:ser>"#)
}

const AXES: &str = r#"<c:axId val="1"/><c:axId val="2"/>"#;
const AX_XML: &str = r#"<c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:tickLblPos val="nextTo"/><c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/></c:valAx>"#;

fn line(names: &[&str]) -> String {
    let ser: String = names.iter().enumerate().map(|(i, n)| series(i, n)).collect();
    format!(r#"<c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/>{ser}{AXES}</c:lineChart>{AX_XML}"#)
}

fn bar(names: &[&str]) -> String {
    let ser: String = names.iter().enumerate().map(|(i, n)| series(i, n)).collect();
    format!(r#"<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{ser}{AXES}</c:barChart>{AX_XML}"#)
}

fn title_of(xml: &str) -> Option<String> {
    let p = with_chart_part(xml);
    chart_of(&p).title.clone()
}

#[test]
fn empty_title_on_a_single_series_pie_is_the_series_name() {
    assert_eq!(title_of(&part(EMPTY_TITLE, "0", &pie("Sales"))).as_deref(), Some("Sales"));
}

#[test]
fn empty_title_on_a_single_series_line_chart_is_the_series_name() {
    assert_eq!(title_of(&part(EMPTY_TITLE, "0", &line(&["Series 1"]))).as_deref(), Some("Series 1"));
}

#[test]
fn empty_title_with_two_series_stays_chart_title() {
    assert_eq!(title_of(&part(EMPTY_TITLE, "0", &bar(&["A", "B"]))).as_deref(), Some("Chart Title"));
}

#[test]
fn authored_title_text_wins() {
    let t = r#"<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>Mine</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>"#;
    assert_eq!(title_of(&part(t, "0", &pie("Sales"))).as_deref(), Some("Mine"));
}

#[test]
fn deleted_automatic_title_stays_hidden() {
    assert_eq!(title_of(&part(EMPTY_TITLE, "1", &pie("Sales"))), None);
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

/// A radar chart part whose categories are `cat` (the inner XML of `c:cat`), with `head` right after
/// `<c:chartSpace>` and `ax_fmt` in the category axis.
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
