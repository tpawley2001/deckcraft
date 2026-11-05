//! A date category axis (`c:dateAx`, ECMA-376 Part 1 §21.2.2.39) survives open and save with its time
//! units (`baseTimeUnit`, `majorUnit`, `majorTimeUnit`, `minorUnit`, `minorTimeUnit`), written in CT_DateAx
//! order and without the catAx-only `lblAlgn` / `noMultiLvlLbl` (PowerPoint rejects those in a dateAx).

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType, DateAxis, TimeUnit};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};

fn chart_deck() -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let mut shape =
        Shape { id: ShapeId(p.alloc_id().expect("id")), name: "Chart".into(), xfrm: Some(Xfrm::new(40.0, 40.0, 480.0, 320.0)), ..Default::default() };
    let mut chart = Chart::sample(ChartType::Line);
    chart.title = None;
    shape.kind = ShapeKind::Chart(Box::new(chart));
    slide.shapes.push(shape);
    p.slides.push(Arc::new(slide));
    p
}

/// A line chart part with date categories whose category axis is `<c:{ax}>` with `units` inside it
/// (after `c:crosses`).
fn line_xml(ax: &str, units: &str) -> String {
    let cats: String = [25204, 25205, 25215, 25223, 25233, 25244, 25254]
        .iter()
        .enumerate()
        .map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#))
        .collect();
    let vals: String = [3, 4, 2, 5, 4, 6, 5].iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S</c:v></c:tx><c:cat><c:numRef><c:f>Sheet1!$A$2:$A$8</c:f><c:numCache><c:formatCode>m/d/yy</c:formatCode><c:ptCount val="7"/>{cats}</c:numCache></c:numRef></c:cat><c:val><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="7"/>{vals}</c:numLit></c:val></c:ser><c:marker val="1"/><c:axId val="1001"/><c:axId val="1002"/></c:lineChart><c:{ax}><c:axId val="1001"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:numFmt formatCode="m/d/yy" sourceLinked="1"/><c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="1002"/><c:crosses val="autoZero"/>{units}</c:{ax}><c:valAx><c:axId val="1002"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:majorGridlines/><c:numFmt formatCode="General" sourceLinked="1"/><c:tickLblPos val="nextTo"/><c:crossAx val="1001"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#
    )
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

/// `p` with its chart's kept original XML (`Chart::raw`) dropped, as after an edit, so a save writes the
/// chart from the model instead of reusing the file's part.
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

/// The first chart part of `p` saved after an edit (written from the model).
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

/// The text of the `<c:{ax}>...</c:{ax}>` element in `xml`.
fn axis_element<'a>(xml: &'a str, ax: &str) -> Option<&'a str> {
    let start = xml.find(&format!("<c:{ax}>"))?;
    let end = xml[start..].find(&format!("</c:{ax}>"))? + start;
    Some(&xml[start..end])
}

/// The local names of the direct children of an axis element, in order.
fn child_names(el: &str) -> Vec<String> {
    let mut out = vec![];
    let mut depth = 0i32;
    let mut rest = &el[el.find('>').expect("open tag") + 1..];
    while let Some(i) = rest.find('<') {
        rest = &rest[i + 1..];
        let end = rest.find('>').expect("tag end");
        let tag = &rest[..end];
        if let Some(_close) = tag.strip_prefix('/') {
            depth -= 1;
        } else {
            let name = tag.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("");
            if depth == 0 {
                out.push(name.trim_start_matches("c:").to_string());
            }
            if !tag.ends_with('/') && !name.starts_with('?') {
                depth += 1;
            }
        }
        rest = &rest[end + 1..];
    }
    out
}

const FULL_UNITS: &str = r#"<c:auto val="1"/><c:lblOffset val="100"/><c:baseTimeUnit val="days"/><c:majorUnit val="1"/><c:majorTimeUnit val="months"/><c:minorUnit val="7"/><c:minorTimeUnit val="days"/>"#;

const CT_DATE_AX_ORDER: &[&str] = &[
    "axId",
    "scaling",
    "delete",
    "axPos",
    "majorGridlines",
    "minorGridlines",
    "title",
    "numFmt",
    "majorTickMark",
    "minorTickMark",
    "tickLblPos",
    "spPr",
    "txPr",
    "crossAx",
    "crosses",
    "crossesAt",
    "auto",
    "lblOffset",
    "baseTimeUnit",
    "majorUnit",
    "majorTimeUnit",
    "minorUnit",
    "minorTimeUnit",
    "extLst",
];

#[test]
fn a_date_axis_reads_its_time_units() {
    let p = with_chart_part(&line_xml("dateAx", FULL_UNITS));
    let want = DateAxis {
        base_time_unit: Some(TimeUnit::Days),
        major_unit: Some(1.0),
        major_time_unit: Some(TimeUnit::Months),
        minor_unit: Some(7.0),
        minor_time_unit: Some(TimeUnit::Days),
        auto: Some(true),
        lbl_offset: Some(100),
    };
    assert_eq!(chart_of(&p).cat_date_axis, Some(want));
}

#[test]
fn an_automatic_date_axis_reads_as_a_date_axis() {
    let p = with_chart_part(&line_xml("dateAx", r#"<c:baseTimeUnit val="years"/>"#));
    assert_eq!(chart_of(&p).cat_date_axis, Some(DateAxis { base_time_unit: Some(TimeUnit::Years), ..Default::default() }));
    let p = with_chart_part(&line_xml("dateAx", ""));
    assert_eq!(chart_of(&p).cat_date_axis, Some(DateAxis::default()), "no unit children: every unit automatic");
}

#[test]
fn a_category_axis_is_not_a_date_axis() {
    let p = with_chart_part(&line_xml("catAx", r#"<c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/>"#));
    assert_eq!(chart_of(&p).cat_date_axis, None);
    let xml = saved_chart_xml(&p);
    assert!(axis_element(&xml, "catAx").is_some(), "still a catAx: {xml}");
    assert!(!xml.contains("c:dateAx"), "no date axis written: {xml}");
}

#[test]
fn a_date_axis_saves_as_a_date_axis_in_schema_order() {
    let p = with_chart_part(&line_xml("dateAx", FULL_UNITS));
    let xml = saved_chart_xml(&p);
    assert!(!xml.contains("<c:catAx>"), "the date axis is not written as a catAx: {xml}");
    let ax = axis_element(&xml, "dateAx").unwrap_or_else(|| panic!("a c:dateAx: {xml}"));
    for el in [
        r#"<c:baseTimeUnit val="days"/>"#,
        r#"<c:majorUnit val="1"/>"#,
        r#"<c:majorTimeUnit val="months"/>"#,
        r#"<c:minorUnit val="7"/>"#,
        r#"<c:minorTimeUnit val="days"/>"#,
        r#"<c:axId val="#,
        r#"<c:crossAx val="#,
    ] {
        assert!(ax.contains(el), "{el} in {ax}");
    }
    let names = child_names(ax);
    for bad in ["lblAlgn", "noMultiLvlLbl"] {
        assert!(!names.iter().any(|n| n == bad), "CT_DateAx has no {bad}: {names:?}");
    }
    let rank: Vec<usize> = names
        .iter()
        .map(|n| CT_DATE_AX_ORDER.iter().position(|o| o == n).unwrap_or_else(|| panic!("{n} is not a CT_DateAx child: {names:?}")))
        .collect();
    assert!(rank.windows(2).all(|w| w[0] < w[1]), "children in CT_DateAx order, each once: {names:?}");
    // Both axes still point at each other.
    let val = axis_element(&xml, "valAx").expect("a value axis");
    let id = |el: &str, tag: &str| -> String {
        let i = el.find(&format!("<c:{tag} val=\"")).expect(tag) + tag.len() + 9;
        el[i..i + el[i..].find('"').expect("quote")].to_string()
    };
    assert_eq!(id(ax, "crossAx"), id(val, "axId"));
    assert_eq!(id(val, "crossAx"), id(ax, "axId"));
}

#[test]
fn a_date_axis_round_trips() {
    let p = with_chart_part(&line_xml("dateAx", FULL_UNITS));
    let again = deckcraft_pptx::import(&deckcraft_pptx::export(&edited(&p)).expect("export")).expect("import");
    assert_eq!(chart_of(&again).cat_date_axis, chart_of(&p).cat_date_axis);
    let p = with_chart_part(&line_xml("dateAx", ""));
    let xml = saved_chart_xml(&p);
    let ax = axis_element(&xml, "dateAx").unwrap_or_else(|| panic!("an automatic date axis stays a dateAx: {xml}"));
    for unit in ["baseTimeUnit", "majorUnit", "majorTimeUnit", "minorUnit", "minorTimeUnit"] {
        assert!(!ax.contains(&format!("<c:{unit} ")), "automatic {unit} is not written: {ax}");
    }
    let again = deckcraft_pptx::import(&deckcraft_pptx::export(&edited(&p)).expect("export")).expect("import");
    assert!(chart_of(&again).cat_date_axis.is_some());
}
