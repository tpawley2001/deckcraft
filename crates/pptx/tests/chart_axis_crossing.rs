//! Value axes in the order and position the file gives (ECMA-376 Part 1 §21.2.2.130 orientation,
//! §21.2.2.33 crosses, §21.2.2.34 crossesAt): a `maxMin` value axis runs from the top down, and an
//! axis with `crosses="max"` / `"min"` / `crossesAt` meets the axis it crosses at that value, as
//! PowerPoint draws python-pptx's `cht-axis-props` deck (horizontal axis at the top for `max`, at
//! 2.75 on a 0..3.5 axis for `crossesAt="2.75"`, columns hanging from the top on a `maxMin` axis).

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

fn line(rgb: &str) -> String {
    format!(r#"<c:spPr><a:ln w="19050"><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></a:ln></c:spPr>"#)
}

fn pts(vals: &[&str]) -> String {
    let p: String = vals.iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect();
    format!(r#"<c:formatCode>General</c:formatCode><c:ptCount val="{}"/>{p}"#, vals.len())
}

/// A scatter chart (markers only, no gridlines) whose X axis (green line, `axPos="b"`) carries
/// `x_cross` (its `c:crosses`/`c:crossesAt`) and whose Y axis (magenta line) is fixed to 0..3.5.
fn scatter_xml(x_cross: &str) -> String {
    format!(
        r#"{HEAD}<c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S</c:v></c:tx><c:spPr><a:ln><a:noFill/></a:ln></c:spPr><c:xVal><c:numLit>{x}</c:numLit></c:xVal><c:yVal><c:numLit>{y}</c:numLit></c:yVal><c:smooth val="0"/></c:ser><c:axId val="1001"/><c:axId val="1002"/></c:scatterChart><c:valAx><c:axId val="1001"/><c:scaling><c:orientation val="minMax"/><c:max val="3"/><c:min val="0"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>{xl}<c:crossAx val="1002"/>{x_cross}<c:crossBetween val="midCat"/></c:valAx><c:valAx><c:axId val="1002"/><c:scaling><c:orientation val="minMax"/><c:max val="3.5"/><c:min val="0"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>{yl}<c:crossAx val="1001"/><c:crosses val="autoZero"/><c:crossBetween val="midCat"/></c:valAx>{TAIL}"#,
        x = pts(&["0.7", "1.8", "2.6"]),
        y = pts(&["2.7", "3.2", "0.8"]),
        xl = line("00C000"),
        yl = line("FF00FF"),
    )
}

/// A clustered column chart, one blue series of four 4s, value axis 0..6 in `orientation`.
fn column_xml(orientation: &str) -> String {
    let cats = r#"<c:strLit><c:ptCount val="4"/><c:pt idx="0"><c:v>A</c:v></c:pt><c:pt idx="1"><c:v>B</c:v></c:pt><c:pt idx="2"><c:v>C</c:v></c:pt><c:pt idx="3"><c:v>D</c:v></c:pt></c:strLit>"#;
    format!(
        r#"{HEAD}<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S</c:v></c:tx><c:spPr><a:solidFill><a:srgbClr val="0000FF"/></a:solidFill></c:spPr><c:invertIfNegative val="0"/><c:cat>{cats}</c:cat><c:val><c:numLit>{v}</c:numLit></c:val></c:ser><c:gapWidth val="150"/><c:axId val="1001"/><c:axId val="1002"/></c:barChart><c:catAx><c:axId val="1001"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:tickLblPos val="nextTo"/><c:crossAx val="1002"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/></c:catAx><c:valAx><c:axId val="1002"/><c:scaling><c:orientation val="{orientation}"/><c:max val="6"/><c:min val="0"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:numFmt formatCode="General" sourceLinked="1"/><c:tickLblPos val="nextTo"/>{yl}<c:crossAx val="1001"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx>{TAIL}"#,
        v = pts(&["4", "4", "4", "4"]),
        yl = line("FF00FF"),
    )
}

/// Pixels (x, y) matching `want` at 2 px per point.
fn pixels(p: &Presentation, want: impl Fn(u8, u8, u8) -> bool) -> Vec<(u32, u32)> {
    let img = render_slide(p, 0, &RenderOpts { scale: 2.0, ..Default::default() });
    let mut out = vec![];
    for y in 0..img.height {
        for x in 0..img.width {
            let px = img.pixel(x, y);
            if want(px[0], px[1], px[2]) {
                out.push((x, y));
            }
        }
    }
    out
}

fn magenta(r: u8, g: u8, b: u8) -> bool {
    r > 200 && g < 80 && b > 200
}

fn green(r: u8, g: u8, b: u8) -> bool {
    r < 80 && g > 150 && b < 80
}

fn blue(r: u8, g: u8, b: u8) -> bool {
    r < 60 && g < 60 && b > 200
}

/// The vertical (magenta) axis line's top and bottom rows: the plot's value range 0..3.5 (or 0..6).
fn y_axis_span(p: &Presentation) -> (f64, f64) {
    let m = pixels(p, magenta);
    assert!(m.len() > 50, "the value axis line is drawn ({} px)", m.len());
    let top = m.iter().map(|q| q.1).min().unwrap();
    let bottom = m.iter().map(|q| q.1).max().unwrap();
    (f64::from(top), f64::from(bottom))
}

/// Where the horizontal (green) axis line sits, as a fraction of the value axis from its top.
fn x_axis_at(x_cross: &str) -> f64 {
    let p = with_chart_part(&scatter_xml(x_cross));
    let (top, bottom) = y_axis_span(&p);
    let g = pixels(&p, green);
    assert!(g.len() > 50, "{x_cross}: the horizontal axis line is drawn ({} px)", g.len());
    let mean = g.iter().map(|q| f64::from(q.1)).sum::<f64>() / g.len() as f64;
    (mean - top) / (bottom - top)
}

#[test]
fn horizontal_axis_follows_crosses() {
    // (crossing, fraction of the 0..3.5 axis from its top): autoZero and min = 0 (bottom), max =
    // 3.5 (top), 2.75 = (3.5 - 2.75) / 3.5 = 0.214 from the top.
    let cases = [
        (r#"<c:crosses val="autoZero"/>"#, 1.0),
        (r#"<c:crosses val="min"/>"#, 1.0),
        (r#"<c:crosses val="max"/>"#, 0.0),
        (r#"<c:crossesAt val="2.75"/>"#, 0.214),
    ];
    for (x_cross, want) in cases {
        let at = x_axis_at(x_cross);
        assert!((at - want).abs() <= 0.03, "{x_cross}: horizontal axis at {at:.3} of the value axis from its top, want {want}");
    }
}

#[test]
fn crossing_settings_survive_a_save() {
    for x_cross in [r#"<c:crosses val="max"/>"#, r#"<c:crossesAt val="2.75"/>"#] {
        let p = with_chart_part(&scatter_xml(x_cross));
        let again = deckcraft_pptx::import(&deckcraft_pptx::export(&p).expect("export")).expect("import");
        let before = render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
        let after = render_slide(&again, 0, &RenderOpts { scale: 1.0, ..Default::default() });
        assert!(before.pixels == after.pixels, "{x_cross}: the saved chart draws the same");
    }
    let p = with_chart_part(&column_xml("maxMin"));
    let again = deckcraft_pptx::import(&deckcraft_pptx::export(&p).expect("export")).expect("import");
    let before = render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    let after = render_slide(&again, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    assert!(before.pixels == after.pixels, "maxMin: the saved chart draws the same");
}

/// Columns of 4 on a 0..6 axis: from the bottom up to 2/6 below the top normally; hanging from
/// the top down to 4/6 on a `maxMin` axis.
#[test]
fn reversed_value_axis_hangs_columns_from_the_top() {
    for (orientation, top_want, bottom_want) in [("minMax", 2.0 / 6.0, 1.0), ("maxMin", 0.0, 4.0 / 6.0)] {
        let p = with_chart_part(&column_xml(orientation));
        let (top, bottom) = y_axis_span(&p);
        let b = pixels(&p, blue);
        assert!(b.len() > 200, "{orientation}: columns drawn");
        let frac = |y: u32| (f64::from(y) - top) / (bottom - top);
        let (bt, bb) = (frac(b.iter().map(|q| q.1).min().unwrap()), frac(b.iter().map(|q| q.1).max().unwrap()));
        assert!(
            (bt - top_want).abs() <= 0.03 && (bb - bottom_want).abs() <= 0.03,
            "{orientation}: columns span {bt:.3}..{bb:.3}, want {top_want:.3}..{bottom_want:.3}"
        );
    }
}

#[test]
fn chart_type_is_unchanged() {
    let p = with_chart_part(&column_xml("maxMin"));
    let c: &Chart = p.slides[0].shapes.iter().find_map(|s| if let ShapeKind::Chart(c) = &s.kind { Some(c.as_ref()) } else { None }).expect("chart");
    assert_eq!(c.kind, ChartType::Column);
}
