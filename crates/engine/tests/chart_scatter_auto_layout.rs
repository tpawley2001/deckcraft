//! A scatter chart with automatic layout (`c:plotArea/c:layout` empty, ECMA-376 Part 1 §21.2.2.88) and
//! a right legend (`c:legendPos val="r"`, §21.2.2.101) fills its frame like PowerPoint: the plot
//! reaches as far right as a column or line chart's would and the legend sits at the frame's right
//! edge. Expected values were measured from PowerPoint's PDF export (72 dpi, points) of a 480 x 320 pt
//! single-series `lineMarker` scatter chart with 18 pt text, an automatic title, the series line set
//! to `a:noFill`, Calibri body text, and string x values (so the points sit at x = 1..4 on a 0..5 axis):
//!
//! | measured (pt from the frame's left edge) | PowerPoint | before this test |
//! |---|---|---|
//! | value axis line                          | 32.0       | 46.0             |
//! | marker centres x = 1, 2, 3, 4            | 104.5, 177.0, 249.5, 322.5 | 109.5, 172.5, 235.5, 299.5 |
//! | legend key centre                        | 422.5      | 383.5            |

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Shape, ShapeId, ShapeKind, defaults};
use deckcraft_render::RenderOpts;

const SCALE: f64 = 2.0;
const FX: f64 = 120.0;
const FY: f64 = 110.0;
const FW: f64 = 480.0;
const FH: f64 = 320.0;

/// A one-slide deck whose only shape is a 480 x 320 pt chart at (120, 110), saved as PPTX.
fn chart_deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    // PowerPoint measured the chart with Calibri as the body font (drawn here with the
    // metric-compatible Carlito), so the legend text is as wide as in its PDF export.
    for m in &mut p.masters {
        Arc::make_mut(m).theme.fonts.minor.latin = "Calibri".to_string();
    }
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let mut shape =
        Shape { id: ShapeId(p.alloc_id().expect("id")), name: "Chart".into(), xfrm: Some(Xfrm::new(FX, FY, FW, FH)), ..Default::default() };
    shape.kind = ShapeKind::Chart(Box::new(Chart::sample(ChartType::Scatter)));
    slide.shapes.push(shape);
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

/// The measured chart: one `lineMarker` scatter series "Sales" (no line, default markers in accent 1),
/// string x values, y 8.2 / 3.2 / 1.4 / 1.2, automatic title, gridlines on the y axis, right legend.
fn chart_xml() -> String {
    let pts = |vals: &[&str]| -> String { vals.iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect() };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:style val="2"/><c:chart><c:title><c:layout/><c:overlay val="0"/></c:title><c:autoTitleDeleted val="0"/><c:plotArea><c:layout/><c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:strRef><c:f>Sheet1!$B$1</c:f><c:strCache><c:ptCount val="1"/>{name}</c:strCache></c:strRef></c:tx><c:spPr><a:ln w="28575"><a:noFill/></a:ln></c:spPr><c:xVal><c:strRef><c:f>Sheet1!$A$2:$A$5</c:f><c:strCache><c:ptCount val="4"/>{x}</c:strCache></c:strRef></c:xVal><c:yVal><c:numRef><c:f>Sheet1!$B$2:$B$5</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="4"/>{y}</c:numCache></c:numRef></c:yVal><c:smooth val="0"/></c:ser><c:axId val="10"/><c:axId val="20"/></c:scatterChart><c:valAx><c:axId val="20"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:majorGridlines/><c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="10"/><c:crossBetween val="midCat"/></c:valAx><c:valAx><c:axId val="10"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:crossAx val="20"/><c:crossBetween val="midCat"/></c:valAx></c:plotArea><c:legend><c:legendPos val="r"/><c:layout/><c:overlay val="0"/></c:legend><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart><c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1800"/></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr></c:chartSpace>"#,
        name = pts(&["Sales"]),
        x = pts(&["1st Qtr", "2nd Qtr", "3rd Qtr", "4th Qtr"]),
        y = pts(&["8.2", "3.2", "1.4", "1.2"]),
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

struct Measured {
    /// Centres (pt from the frame's left edge) of the blue blobs, left to right: the four markers,
    /// then the legend key.
    blobs: Vec<f64>,
    /// The value axis line (pt from the frame's left edge): the left-most column inside the plot rows
    /// that is a long run of grey.
    axis: f64,
}

fn measure() -> Measured {
    let deck = with_chart(&chart_deck(), &chart_xml());
    let p = deckcraft_pptx::import(&deck).expect("import");
    let img = deckcraft_render::render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let px = |x: u32, y: u32| img.pixel(x, y);
    let blue = |x: u32, y: u32| {
        let q = px(x, y);
        i32::from(q[2]) > i32::from(q[0]) + 40
    };
    let (x0, x1) = ((FX * SCALE) as u32, ((FX + FW) * SCALE) as u32);
    let (y0, y1) = (((FY + 40.0) * SCALE) as u32, ((FY + FH - 30.0) * SCALE) as u32);
    let cols: Vec<u32> = (x0..x1).filter(|&x| (y0..y1).any(|y| blue(x, y))).collect();
    let mut blobs = Vec::new();
    let mut i = 0;
    while i < cols.len() {
        let mut j = i;
        while j + 1 < cols.len() && cols[j + 1] == cols[j] + 1 {
            j += 1;
        }
        blobs.push((f64::from(cols[i] + cols[j]) / 2.0) / SCALE - FX);
        i = j + 1;
    }
    let grey = |x: u32, y: u32| {
        let q = px(x, y);
        let m = q[0].max(q[1]).max(q[2]);
        m < 200 && q[0].abs_diff(q[2]) < 30
    };
    let axis = (x0..x1)
        .find(|&x| (y0..y1).filter(|&y| grey(x, y)).count() as f64 > 0.6 * f64::from(y1 - y0))
        .map(|x| f64::from(x) / SCALE - FX)
        .expect("a value axis line");
    Measured { blobs, axis }
}

#[test]
fn scatter_plot_spans_the_frame_like_powerpoint() {
    let m = measure();
    assert_eq!(m.blobs.len(), 5, "four markers and one legend key: {:?}", m.blobs);
    assert!((m.axis - 32.0).abs() <= 2.5, "value axis line at {:.1} pt (PowerPoint 32.0)", m.axis);
    let want = [104.5, 177.0, 249.5, 322.5];
    for (got, want) in m.blobs.iter().zip(want) {
        assert!((got - want).abs() <= 3.0, "marker centres {:?}, PowerPoint {want:?}", &m.blobs[..4]);
    }
}

#[test]
fn scatter_right_legend_sits_at_the_frame_edge_like_powerpoint() {
    let m = measure();
    let key = *m.blobs.last().expect("a legend key");
    assert!((key - 422.5).abs() <= 3.0, "legend key centre at {key:.1} pt (PowerPoint 422.5)");
}
