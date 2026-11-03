//! 100% stacked line and area charts (`c:grouping val="percentStacked"`, ECMA-376 Part 1
//! §21.2.2.76): read as their own chart types, saved back as 100% stacked, and drawn with each
//! category normalised to 100%, as PowerPoint draws them.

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
        Shape { id: ShapeId(p.alloc_id().expect("id")), name: "Chart".into(), xfrm: Some(Xfrm::new(40.0, 40.0, 480.0, 320.0)), ..Default::default() };
    let mut chart = Chart::sample(ChartType::Column);
    chart.title = None;
    shape.kind = ShapeKind::Chart(Box::new(chart));
    slide.shapes.push(shape);
    p.slides.push(Arc::new(slide));
    p
}

/// A chart part with one `group` (`lineChart`, `areaChart`, `area3DChart`) of two series:
/// A = [1, 2, 1, 4] in blue and B = [1, 6, 3, 4] in red (category totals 2, 8, 4, 8).
fn chart_xml(group: &str, grouping: &str) -> String {
    let pts = |vals: &[&str]| -> String { vals.iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect() };
    let line = group == "lineChart";
    let ser = |i: usize, name: &str, rgb: &str, vals: &[&str]| -> String {
        let sp_pr = if line {
            format!(
                r#"<c:spPr><a:ln w="38100"><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></a:ln></c:spPr><c:marker><c:symbol val="none"/></c:marker>"#
            )
        } else {
            format!(r#"<c:spPr><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill><a:ln><a:noFill/></a:ln></c:spPr>"#)
        };
        format!(
            r#"<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx><c:v>{name}</c:v></c:tx>{sp_pr}<c:cat><c:strLit><c:ptCount val="4"/>{cats}</c:strLit></c:cat><c:val><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="4"/>{vals}</c:numLit></c:val>{smooth}</c:ser>"#,
            cats = pts(&["W", "X", "Y", "Z"]),
            vals = pts(vals),
            smooth = if line { r#"<c:smooth val="0"/>"# } else { "" },
        )
    };
    let view3d = if group == "area3DChart" { r#"<c:view3D><c:rotX val="15"/><c:rotY val="20"/><c:rAngAx val="0"/></c:view3D>"# } else { "" };
    let ax3 = if group == "area3DChart" { r#"<c:axId val="1003"/>"# } else { "" };
    let ser_ax = if group == "area3DChart" {
        r#"<c:serAx><c:axId val="1003"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/><c:axPos val="b"/><c:crossAx val="1002"/><c:crosses val="autoZero"/></c:serAx>"#
    } else {
        ""
    };
    let marker = if line { r#"<c:marker val="1"/>"# } else { "" };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:chart><c:autoTitleDeleted val="1"/>{view3d}<c:plotArea><c:layout/><c:{group}><c:grouping val="{grouping}"/><c:varyColors val="0"/>{a}{b}{marker}<c:axId val="1001"/><c:axId val="1002"/>{ax3}</c:{group}><c:catAx><c:axId val="1001"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:tickLblPos val="nextTo"/><c:crossAx val="1002"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/></c:catAx><c:valAx><c:axId val="1002"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:numFmt formatCode="0%" sourceLinked="1"/><c:tickLblPos val="nextTo"/><c:crossAx val="1001"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx>{ser_ax}</c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#,
        a = ser(0, "A", "0000FF", &["1", "2", "1", "4"]),
        b = ser(1, "B", "FF0000", &["1", "6", "3", "4"]),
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

/// The chart type's serde name (`percentLine`…), so this file compiles before the variants exist.
fn kind_name(k: ChartType) -> String {
    serde_json::to_value(k).expect("serialize").as_str().expect("string").to_string()
}

/// Every chart part the saved deck holds, concatenated.
fn saved_chart_xml(p: &Presentation) -> String {
    let bytes = deckcraft_pptx::export(p).expect("export");
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut all = String::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("entry");
        let name = entry.name().to_string();
        if name.starts_with("ppt/charts/chart") && name.ends_with(".xml") {
            entry.read_to_string(&mut all).expect("read");
        }
    }
    all
}

/// Change one data value, so the chart is written from the model rather than any kept copy of the
/// part as read.
fn edit_first_value(p: &mut Presentation) {
    let slide = Arc::make_mut(&mut p.slides[0]);
    let c = slide
        .shapes
        .iter_mut()
        .find_map(|s| match &mut s.kind {
            ShapeKind::Chart(c) => Some(c),
            _ => None,
        })
        .expect("a chart");
    c.series[0].values[0] = Some(1.5);
}

#[test]
fn percent_stacked_groups_read_as_their_own_types() {
    for (group, want) in [("lineChart", "percentLine"), ("areaChart", "percentArea"), ("area3DChart", "percentArea")] {
        let p = with_chart_part(&chart_xml(group, "percentStacked"));
        let k = chart_of(&p).kind;
        assert_eq!(kind_name(k), want, "{group} percentStacked");
        assert!(k.percent() && k.stacked(), "{group}: {want} is a percent and a stacked type");
    }
}

#[test]
fn plain_stacked_groups_stay_stacked() {
    for (group, want) in [("lineChart", "stackedLine"), ("areaChart", "stackedArea")] {
        let mut p = with_chart_part(&chart_xml(group, "stacked"));
        let k = chart_of(&p).kind;
        edit_first_value(&mut p);
        assert_eq!(kind_name(k), want, "{group} stacked");
        assert!(!k.percent(), "{group} stacked is not a percent type");
        assert!(saved_chart_xml(&p).contains(r#"<c:grouping val="stacked"/>"#), "{group} saves as stacked");
    }
}

#[test]
fn percent_stacked_groups_save_as_percent_stacked() {
    for (group, tag) in [("lineChart", "<c:lineChart>"), ("areaChart", "<c:area")] {
        let mut p = with_chart_part(&chart_xml(group, "percentStacked"));
        edit_first_value(&mut p);
        let xml = saved_chart_xml(&p);
        assert!(xml.contains(tag), "{group}: saved as the same kind of group: {xml}");
        assert!(xml.contains(r#"<c:grouping val="percentStacked"/>"#), "{group}: grouping kept: {xml}");
        // And again after a second round trip.
        let again = deckcraft_pptx::import(&deckcraft_pptx::export(&p).expect("export")).expect("import");
        assert_eq!(kind_name(chart_of(&again).kind), kind_name(chart_of(&p).kind), "{group}: second round trip");
    }
}

/// The topmost pixel row of strongly red pixels in each column that has any, at 2 px per point.
fn red_tops(p: &Presentation) -> Vec<(u32, u32)> {
    let img = render_slide(p, 0, &RenderOpts { scale: 2.0, ..Default::default() });
    let mut tops = vec![];
    for x in 0..img.width {
        let top = (0..img.height).find(|&y| {
            let px = img.pixel(x, y);
            px[0] > 200 && px[1] < 60 && px[2] < 60
        });
        if let Some(y) = top {
            tops.push((x, y));
        }
    }
    tops
}

/// Series B tops the stack and is 100% of every category once normalised, so its top edge runs
/// level across the plot. Unnormalised it follows the totals 2, 8, 4, 8.
fn assert_top_edge_flat(group: &str) {
    let p = with_chart_part(&chart_xml(group, "percentStacked"));
    let tops = red_tops(&p);
    assert!(tops.len() > 100, "{group}: red series drawn ({} columns)", tops.len());
    // The interior of the red run (away from the ends, where a line's caps or the area's edges sit).
    let (x0, x1) = (tops.first().unwrap().0, tops.last().unwrap().0);
    let span = x1 - x0;
    let inner: Vec<u32> = tops.iter().filter(|(x, _)| *x > x0 + span / 10 && *x < x1 - span / 10).map(|t| t.1).collect();
    let (lo, hi) = (inner.iter().min().copied().unwrap(), inner.iter().max().copied().unwrap());
    assert!(hi - lo <= 3, "{group}: top edge of the 100% series spans rows {lo}..{hi}, want level");
}

#[test]
fn percent_area_top_series_is_level_at_100_percent() {
    assert_top_edge_flat("areaChart");
}

#[test]
fn percent_line_top_series_is_level_at_100_percent() {
    assert_top_edge_flat("lineChart");
}
