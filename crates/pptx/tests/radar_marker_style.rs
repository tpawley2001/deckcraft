//! Radar charts in marker style (`c:radarStyle val="marker"`, ECMA-376 Part 1 §21.2.2.155) draw the
//! automatic series markers at every point, as PowerPoint does (python-pptx's `cht-chart-type`
//! deck: diamonds for series 0, squares for series 1, about 10 pt across); a series with
//! `c:marker/c:symbol val="none"` draws none.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_engine::render::{RenderOpts, render_slide};
use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};

const SCALE: f64 = 4.0;

/// A one-series radar part: style `style`, the series' own `c:marker` XML `marker`. The first
/// point (the top spoke) is the largest, so its vertex is the series' topmost point.
fn radar_xml(style: &str, marker: &str) -> String {
    let vals = [40, 10, 12, 10, 12];
    let pts: String = vals.iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect();
    let cats: String = (0..vals.len()).map(|i| format!(r#"<c:pt idx="{i}"><c:v>C{i}</c:v></c:pt>"#)).collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:radarChart><c:radarStyle val="{style}"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S</c:v></c:tx>{marker}<c:cat><c:strLit><c:ptCount val="5"/>{cats}</c:strLit></c:cat><c:val><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="5"/>{pts}</c:numLit></c:val></c:ser><c:axId val="1001"/><c:axId val="1002"/></c:radarChart><c:catAx><c:axId val="1001"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:majorGridlines/><c:tickLblPos val="nextTo"/><c:crossAx val="1002"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/></c:catAx><c:valAx><c:axId val="1002"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:majorGridlines/><c:numFmt formatCode="General" sourceLinked="1"/><c:tickLblPos val="nextTo"/><c:crossAx val="1001"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#
    )
}

/// The topmost row (in points) holding the series' colour: the automatic accent, clearly blue,
/// unlike the grey gridlines and the dark labels.
fn top_of_series_ink(xml: &str) -> f64 {
    let p = with_chart_part(xml);
    let img = render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    for y in 0..img.height {
        for x in 0..img.width {
            let [r, g, b, _] = img.pixel(x, y);
            if i32::from(b) > i32::from(r) + 60 && i32::from(b) > i32::from(g) + 25 {
                return f64::from(y) / SCALE;
            }
        }
    }
    panic!("no series ink found");
}

#[test]
fn marker_style_draws_a_marker_at_the_top_vertex() {
    let standard = top_of_series_ink(&radar_xml("standard", ""));
    let marker = top_of_series_ink(&radar_xml("marker", ""));
    assert!(standard - marker >= 2.0, "the marker reaches above the line's own vertex: standard top {standard:.2} pt, marker top {marker:.2} pt");
}

#[test]
fn marker_style_with_symbol_none_draws_no_marker() {
    let standard = top_of_series_ink(&radar_xml("standard", ""));
    let none = top_of_series_ink(&radar_xml("marker", r#"<c:marker><c:symbol val="none"/></c:marker>"#));
    assert!((standard - none).abs() <= 0.5, "standard top {standard:.2} pt, symbol none top {none:.2} pt");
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
