//! Scatter and bubble series whose X values (`c:xVal`, ECMA-376 Part 1 §21.2.2.235) are text plot at
//! x = 1, 2, 3 ..., as PowerPoint draws them (measured from its PDF of a python-pptx scatter deck with
//! xVal "1st Qtr".."4th Qtr": points at 1..4 on a numeric 0..5 axis). Numeric X values are kept.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};

const AX_XML: &str = r#"<c:axId val="1"/><c:axId val="2"/></PLOT><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:majorGridlines/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/><c:crossBetween val="midCat"/></c:valAx><c:valAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:tickLblPos val="nextTo"/><c:crossAx val="2"/><c:crossBetween val="midCat"/></c:valAx>"#;

fn str_cache(vals: &[&str]) -> String {
    let pts: String = vals.iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect();
    format!(r#"<c:strRef><c:f>Sheet1!$A$2:$A$5</c:f><c:strCache><c:ptCount val="{}"/>{pts}</c:strCache></c:strRef>"#, vals.len())
}

fn num_cache(vals: &[&str]) -> String {
    let pts: String = vals.iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect();
    format!(
        r#"<c:numRef><c:f>Sheet1!$B$2:$B$5</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="{}"/>{pts}</c:numCache></c:numRef>"#,
        vals.len()
    )
}

const Y: [&str; 4] = ["8.2", "3.2", "1.4", "1.2"];

/// One scatter series with the given inner XML of `c:xVal` (or no `c:xVal` when `None`).
fn scatter(x: Option<String>) -> String {
    let x = x.map(|x| format!("<c:xVal>{x}</c:xVal>")).unwrap_or_default();
    let ser = format!(
        r#"<c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>Sales</c:v></c:tx>{x}<c:yVal>{}</c:yVal><c:smooth val="0"/></c:ser>"#,
        num_cache(&Y)
    );
    let plot =
        format!(r#"<c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/>{ser}{AX_XML}"#).replace("</PLOT>", "</c:scatterChart>");
    part(&plot)
}

fn bubble(x: String) -> String {
    let ser = format!(
        r#"<c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>Sales</c:v></c:tx><c:xVal>{x}</c:xVal><c:yVal>{}</c:yVal><c:bubbleSize>{}</c:bubbleSize><c:bubble3D val="0"/></c:ser>"#,
        num_cache(&Y),
        num_cache(&["1", "2", "3", "4"])
    );
    let plot = format!(r#"<c:bubbleChart><c:varyColors val="0"/>{ser}{AX_XML}"#).replace("</PLOT>", "</c:bubbleChart>");
    part(&plot)
}

fn part(plot: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/>{plot}</c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#
    )
}

fn xs(xml: &str) -> Vec<Option<f64>> {
    let p = with_chart_part(xml);
    let c = chart_of(&p);
    assert!(matches!(c.kind, ChartType::Scatter | ChartType::Bubble), "kind {:?}", c.kind);
    c.series[0].x_values.clone()
}

fn one_to(n: usize) -> Vec<Option<f64>> {
    (1..=n).map(|i| Some(i as f64)).collect()
}

#[test]
fn text_x_values_plot_at_one_to_n() {
    assert_eq!(xs(&scatter(Some(str_cache(&["1st Qtr", "2nd Qtr", "3rd Qtr", "4th Qtr"])))), one_to(4));
}

#[test]
fn one_text_cell_makes_the_whole_series_one_to_n() {
    assert_eq!(xs(&scatter(Some(str_cache(&["10", "20", "n/a", "40"])))), one_to(4));
}

#[test]
fn numeric_strings_in_a_str_ref_are_still_numbers() {
    assert_eq!(xs(&scatter(Some(str_cache(&["3", " 4.5 ", "6", "7"])))), vec![Some(3.0), Some(4.5), Some(6.0), Some(7.0)]);
}

#[test]
fn numeric_x_values_are_kept() {
    assert_eq!(xs(&scatter(Some(num_cache(&["0.5", "7.2", "3", "4"])))), vec![Some(0.5), Some(7.2), Some(3.0), Some(4.0)]);
}

#[test]
fn missing_x_values_plot_at_one_to_n() {
    assert_eq!(xs(&scatter(None)), one_to(4));
}

#[test]
fn bubble_text_x_values_plot_at_one_to_n() {
    assert_eq!(xs(&bubble(str_cache(&["North", "South", "East", "West"]))), one_to(4));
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
