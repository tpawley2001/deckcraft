//! An XY scatter chart (`c:scatterChart`, ECMA-376 Part 1 §21.2.2.161) draws the line through its
//! points for the line styles (`c:scatterStyle` lineMarker / smoothMarker, §21.2.2.193) unless the
//! series line is `a:ln/a:noFill`; a `marker` style chart with no series line stays dots only.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Shape, ShapeId, ShapeKind, defaults};
use deckcraft_render::RenderOpts;

/// A one-slide deck whose only shape is a full-slide chart, saved as PPTX.
fn chart_deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let mut shape =
        Shape { id: ShapeId(p.alloc_id().expect("id")), name: "XY".into(), xfrm: Some(Xfrm::new(0.0, 0.0, 960.0, 540.0)), ..Default::default() };
    shape.kind = ShapeKind::Chart(Box::new(Chart::sample(ChartType::Scatter)));
    slide.shapes.push(shape);
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

/// The chart part: one series through (0,0) (2,0.5) (4,1) (6,1.3) (8,1.5), no title, no legend.
/// `ser_extra` goes after `c:tx` (spPr, marker) and `smooth` sets `c:smooth`.
fn chart_xml(style: &str, ser_extra: &str, smooth: bool) -> String {
    let pts = |vals: &[f64]| {
        let mut s = format!(r#"<c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="{}"/>"#, vals.len());
        for (i, v) in vals.iter().enumerate() {
            s.push_str(&format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#));
        }
        s + "</c:numLit>"
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:scatterChart><c:scatterStyle val="{style}"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S</c:v></c:tx>{ser_extra}<c:xVal>{x}</c:xVal><c:yVal>{y}</c:yVal><c:smooth val="{sm}"/></c:ser><c:axId val="1"/><c:axId val="2"/></c:scatterChart><c:valAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:numFmt formatCode="General" sourceLinked="1"/><c:tickLblPos val="nextTo"/><c:crossAx val="2"/><c:crosses val="autoZero"/><c:crossBetween val="midCat"/></c:valAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:numFmt formatCode="General" sourceLinked="1"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="midCat"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#,
        x = pts(&[0.0, 2.0, 4.0, 6.0, 8.0]),
        y = pts(&[0.0, 0.5, 1.0, 1.3, 1.5]),
        sm = u8::from(smooth),
    )
}

/// `bytes` with its first chart part replaced by `xml`.
fn with_chart(bytes: &[u8], xml: &str) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    let mut replaced = false;
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).expect("entry");
        let name = e.name().to_string();
        let mut d = vec![];
        e.read_to_end(&mut d).expect("read");
        if !replaced && name.starts_with("ppt/charts/chart") && name.ends_with(".xml") {
            d = xml.as_bytes().to_vec();
            replaced = true;
        }
        out.start_file(name, opts).expect("start");
        out.write_all(&d).expect("write");
    }
    assert!(replaced, "the deck has a chart part");
    out.finish().expect("finish").into_inner()
}

/// Rows of coloured (saturated) pixels in the 9 px wide column strip half-way between the 2nd and
/// 3rd points, where only a connecting line can be drawn. Gridlines, axes and text are grey.
fn line_rows(style: &str, ser_extra: &str, smooth: bool) -> usize {
    let deck = with_chart(&chart_deck(), &chart_xml(style, ser_extra, smooth));
    let p = deckcraft_pptx::import(&deck).expect("import");
    let img = deckcraft_render::render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    let (w, h) = (img.width, img.height);
    let sat = |x: u32, y: u32| {
        let q = img.pixel(x, y);
        let (mx, mn) = (q[0].max(q[1]).max(q[2]), q[0].min(q[1]).min(q[2]));
        mx - mn > 60
    };
    // Points at x = 2 and x = 4: find the columns holding coloured ink, then look between them.
    let cols: Vec<u32> = (0..w).filter(|&x| (0..h).any(|y| sat(x, y))).collect();
    assert!(!cols.is_empty(), "{style}: the series draws something");
    let (lo, hi) = (cols[0], *cols.last().unwrap());
    // The axis runs 0..8 (or 0..10) left to right: x = 3 is 3/8 of the way from the first point
    // to the last.
    let mid = lo + (hi - lo) * 3 / 8;
    (0..h).filter(|&y| (mid.saturating_sub(4)..=mid + 4).any(|x| sat(x, y))).count()
}

const RED_LINE: &str = r#"<c:spPr><a:ln w="28575"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln></c:spPr>"#;
const NO_LINE: &str = r#"<c:spPr><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:ln w="28575"><a:noFill/></a:ln></c:spPr>"#;

#[test]
fn smooth_marker_style_without_series_line_draws_the_curve() {
    // The measured PowerPoint case: smoothMarker, c:smooth 1, no c:spPr.
    let n = line_rows("smoothMarker", "", true);
    assert!(n >= 2, "a connecting curve is drawn between the points ({n} rows)");
}

#[test]
fn line_marker_style_with_a_red_line_draws_it() {
    let n = line_rows("lineMarker", RED_LINE, false);
    // A 2.25 pt line at a gentle slope covers a few rows of the strip, not the whole plot.
    assert!((2..=40).contains(&n), "a 2.25 pt connecting line is drawn ({n} rows)");
}

#[test]
fn explicit_no_fill_line_draws_no_line() {
    assert_eq!(line_rows("lineMarker", NO_LINE, false), 0, "a:ln/a:noFill: markers only");
}

#[test]
fn marker_style_without_series_line_stays_dots_only() {
    assert_eq!(line_rows("marker", "", false), 0, "scatterStyle marker with no series line: markers only");
}

#[test]
fn chart_made_in_the_app_draws_its_lines() {
    let mut p = defaults::new_presentation(None);
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    p.slides.clear();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let mut c = Chart::sample(ChartType::Scatter);
    c.title = None;
    c.legend = None;
    c.series.truncate(1);
    c.series[0].x_values = vec![Some(0.0), Some(8.0)];
    c.series[0].values = vec![Some(0.0), Some(8.0)];
    let sh = Shape {
        id: ShapeId(p.alloc_id().expect("id")),
        xfrm: Some(Xfrm::new(0.0, 0.0, 960.0, 540.0)),
        kind: ShapeKind::Chart(Box::new(c)),
        ..Default::default()
    };
    slide.shapes.push(sh);
    p.slides.push(Arc::new(slide));
    let img = deckcraft_render::render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    // The diagonal from (0,0) to (8,8) crosses the slide's centre column; the two markers don't.
    let sat = |x: u32, y: u32| {
        let q = img.pixel(x, y);
        q[0].max(q[1]).max(q[2]) - q[0].min(q[1]).min(q[2]) > 60
    };
    let n = (0..img.height).filter(|&y| (476..=484).any(|x| sat(x, y))).count();
    assert!(n >= 2, "an in-app scatter chart draws the line through its points ({n} rows)");
}
