//! Category data stored as date serials with a date format (`c:numCache/c:formatCode`, ECMA-376
//! Part 1 §21.2.2.71) is labelled with dates, as PowerPoint draws it ("1/5/02", not "37261.0").
//! Expected values follow Excel's 1900 date system (serial 60 is the fictitious 1900-02-29) and the
//! 1904 system (`c:date1904`, 1462 days later), checked against PowerPoint's own render of
//! python-pptx's `cht-chart-type` deck (37261 -> "1/5/02", 25204 -> "1/1/69").

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::numfmt;
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};

#[test]
fn date_and_time_format_codes() {
    let cases: &[(&str, f64, &str)] = &[
        ("m/d/yy", 37261.0, "1/5/02"),
        ("m/d/yy", 25204.0, "1/1/69"),
        ("m/d/yyyy", 45658.0, "1/1/2025"),
        ("mm/dd/yy", 37265.0, "01/09/02"),
        ("yyyy-mm-dd", 37261.0, "2002-01-05"),
        ("d-mmm", 37261.0, "5-Jan"),
        ("mmm-yy", 37261.0, "Jan-02"),
        ("mmmm d, yyyy", 37261.0, "January 5, 2002"),
        ("dddd", 37261.0, "Saturday"),
        ("ddd d mmm", 37261.0, "Sat 5 Jan"),
        ("mmmmm", 37261.0, "J"),
        ("[$-409]m/d/yy", 37261.0, "1/5/02"),
        // Excel's 1900 leap-year bug: serial 60 is 29 February 1900.
        ("m/d/yyyy", 59.0, "2/28/1900"),
        ("m/d/yyyy", 60.0, "2/29/1900"),
        ("m/d/yyyy", 61.0, "3/1/1900"),
        ("m/d/yyyy", 1.0, "1/1/1900"),
        // Time of day from the fraction; m after h is minutes.
        ("h:mm", 37261.75, "18:00"),
        ("h:mm AM/PM", 37261.75, "6:00 PM"),
        ("hh:mm:ss", 0.5 + 1.0 / 24.0 / 60.0 * 5.0 + 1.0 / 86400.0 * 7.0, "12:05:07"),
        ("m/d/yy h:mm", 37261.25, "1/5/02 6:00"),
        ("yyyy\\-mm", 37261.0, "2002-01"),
        ("\"Week of\" m/d", 37261.0, "Week of 1/5"),
    ];
    for (code, v, want) in cases {
        assert_eq!(numfmt::format(code, *v, None), *want, "format {code:?} of {v}");
    }
}

#[test]
fn number_formats_are_unchanged() {
    assert_eq!(numfmt::format("General", 37261.0, None), "37261");
    assert_eq!(numfmt::format("0%", 0.25, None), "25%");
    assert_eq!(numfmt::format("#,##0", 1234.0, None), "1,234");
    assert_eq!(numfmt::format("0.0", 2.0, None), "2.0");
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
fn radar_xml(head: &str, cat: &str, ax_fmt: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">{head}<c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:radarChart><c:radarStyle val="marker"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S</c:v></c:tx><c:cat>{cat}</c:cat><c:val><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="3"/><c:pt idx="0"><c:v>32</c:v></c:pt><c:pt idx="1"><c:v>12</c:v></c:pt><c:pt idx="2"><c:v>20</c:v></c:pt></c:numLit></c:val></c:ser><c:axId val="1001"/><c:axId val="1002"/></c:radarChart><c:catAx><c:axId val="1001"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/>{ax_fmt}<c:majorGridlines/><c:tickLblPos val="nextTo"/><c:crossAx val="1002"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/></c:catAx><c:valAx><c:axId val="1002"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:majorGridlines/><c:numFmt formatCode="General" sourceLinked="1"/><c:tickLblPos val="nextTo"/><c:crossAx val="1001"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#
    )
}

fn num_cache(code: &str, vals: &[&str]) -> String {
    let pts: String = vals.iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect();
    format!(
        r#"<c:numRef><c:f>Sheet1!$A$2:$A$4</c:f><c:numCache><c:formatCode>{code}</c:formatCode><c:ptCount val="{}"/>{pts}</c:numCache></c:numRef>"#,
        vals.len()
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

fn labels(c: &Chart) -> Vec<String> {
    (0..c.categories.len()).map(|i| c.category_label(i)).collect()
}

#[test]
fn date_categories_label_as_dates() {
    let p = with_chart_part(&radar_xml("", &num_cache("m/d/yy", &["37261.0", "37262.0", "37263.0"]), ""));
    assert_eq!(labels(chart_of(&p)), ["1/5/02", "1/6/02", "1/7/02"]);
    assert_eq!(chart_of(&p).category_label(99), "", "out of range");
    // The same after a save and reopen.
    let again = deckcraft_pptx::import(&deckcraft_pptx::export(&p).expect("export")).expect("import");
    assert_eq!(labels(chart_of(&again)), ["1/5/02", "1/6/02", "1/7/02"], "after a round trip");
}

#[test]
fn an_unlinked_axis_format_wins_over_the_source_format() {
    let p = with_chart_part(&radar_xml("", &num_cache("m/d/yy", &["37261", "37262", "37263"]), r#"<c:numFmt formatCode="d-mmm" sourceLinked="0"/>"#));
    assert_eq!(labels(chart_of(&p)), ["5-Jan", "6-Jan", "7-Jan"]);
}

#[test]
fn the_1904_date_system_is_honoured_and_kept() {
    // 35799 in the 1904 system is 5 January 2002.
    let p = with_chart_part(&radar_xml(r#"<c:date1904 val="1"/>"#, &num_cache("m/d/yy", &["35799", "35800", "35801"]), ""));
    assert_eq!(labels(chart_of(&p)), ["1/5/02", "1/6/02", "1/7/02"]);
    let again = deckcraft_pptx::import(&deckcraft_pptx::export(&p).expect("export")).expect("import");
    assert_eq!(labels(chart_of(&again)), ["1/5/02", "1/6/02", "1/7/02"], "the 1904 flag survives a save");
}

#[test]
fn text_and_plain_number_categories_are_unchanged() {
    let text = r#"<c:strLit><c:ptCount val="3"/><c:pt idx="0"><c:v>North</c:v></c:pt><c:pt idx="1"><c:v>3/4</c:v></c:pt><c:pt idx="2"><c:v>East</c:v></c:pt></c:strLit>"#;
    let p = with_chart_part(&radar_xml("", text, ""));
    assert_eq!(labels(chart_of(&p)), ["North", "3/4", "East"]);
    let p = with_chart_part(&radar_xml("", &num_cache("General", &["2019", "2020", "2021"]), ""));
    assert_eq!(labels(chart_of(&p)), ["2019", "2020", "2021"]);
}
