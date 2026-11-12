//! Gridlines of the axis that runs across the plot (`c:majorGridlines` on a `c:catAx`, or on a
//! scatter chart's X `c:valAx`, ECMA-376 Part 1 §21.2.2.100): PowerPoint draws them as vertical
//! lines, at every X major tick of a scatter chart and at the category boundaries of a column chart
//! (`c:crossBetween val="between"`). The gridlines here are red so they can be found in pixels.

use std::io::{Cursor, Read, Write};

use deckcraft_engine::render::{Image, RenderOpts, render_slide};
use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{Presentation, Shape, ShapeKind, defaults};

const NS: &str =
    r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;
const SCALE: f64 = 2.0;
const X0: f64 = 40.0;
const Y0: f64 = 40.0;
const W: f64 = 480.0;
const H: f64 = 300.0;
const RED_GRID: &str =
    r#"<c:majorGridlines><c:spPr><a:ln w="12700"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln></c:spPr></c:majorGridlines>"#;
const NO_TICKS: &str = r#"<c:majorTickMark val="none"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>"#;

fn pts(vals: &[&str]) -> String {
    vals.iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect()
}

fn nums(vals: &[&str]) -> String {
    format!(
        r#"<c:numRef><c:f>Sheet1!$B$2</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="{}"/>{}</c:numCache></c:numRef>"#,
        vals.len(),
        pts(vals)
    )
}

fn scatter_xml() -> String {
    let ser = format!(
        r#"<c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>Y</c:v></c:tx><c:spPr><a:ln w="19050"><a:noFill/></a:ln></c:spPr><c:marker><c:symbol val="circle"/><c:size val="5"/><c:spPr><a:solidFill><a:srgbClr val="4472C4"/></a:solidFill></c:spPr></c:marker><c:xVal>{}</c:xVal><c:yVal>{}</c:yVal><c:smooth val="0"/></c:ser>"#,
        nums(&["0.7", "1.8", "2.6"]),
        nums(&["2.7", "3.2", "0.8"])
    );
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><c:chartSpace {NS}><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/>{ser}<c:axId val="1"/><c:axId val="2"/></c:scatterChart><c:valAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/>{RED_GRID}<c:numFmt formatCode="General" sourceLinked="1"/>{NO_TICKS}<c:crossAx val="2"/><c:crosses val="autoZero"/><c:crossBetween val="midCat"/></c:valAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:numFmt formatCode="General" sourceLinked="1"/>{NO_TICKS}<c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="midCat"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#
    )
}

fn column_xml(cat_grid: bool) -> String {
    let cats =
        format!(r#"<c:strRef><c:f>Sheet1!$A$2:$A$5</c:f><c:strCache><c:ptCount val="4"/>{}</c:strCache></c:strRef>"#, pts(&["A", "B", "C", "D"]));
    let ser = format!(
        r#"<c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S</c:v></c:tx><c:spPr><a:solidFill><a:srgbClr val="4472C4"/></a:solidFill></c:spPr><c:invertIfNegative val="0"/><c:cat>{cats}</c:cat><c:val>{}</c:val></c:ser>"#,
        nums(&["1", "2", "3", "4"])
    );
    let grid = if cat_grid { RED_GRID } else { "" };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><c:chartSpace {NS}><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{ser}<c:gapWidth val="219"/><c:axId val="10"/><c:axId val="20"/></c:barChart><c:catAx><c:axId val="10"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/>{grid}<c:numFmt formatCode="General" sourceLinked="1"/>{NO_TICKS}<c:crossAx val="20"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/></c:catAx><c:valAx><c:axId val="20"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:numFmt formatCode="General" sourceLinked="1"/>{NO_TICKS}<c:crossAx val="10"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#
    )
}

/// A deck whose one chart part is `xml` (a column chart is exported, its part replaced, re-imported).
fn import(xml: &str) -> Presentation {
    let mut p = defaults::new_presentation(None);
    let layout = defaults::layout_of_kind(&p, deckcraft_model::LayoutType::Blank).unwrap_or_default();
    let mut s = defaults::new_slide(&mut p, layout).expect("slide");
    s.shapes.push(Shape {
        xfrm: Some(Xfrm::new(X0, Y0, W, H)),
        kind: ShapeKind::Chart(Box::new(Chart::sample(ChartType::Column))),
        ..Default::default()
    });
    p.slides = vec![std::sync::Arc::new(s)];
    let mut z = zip::ZipArchive::new(Cursor::new(deckcraft_pptx::export(&p).expect("export"))).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..z.len() {
        let mut f = z.by_index(i).expect("entry");
        let name = f.name().to_string();
        let mut d = vec![];
        f.read_to_end(&mut d).expect("read");
        if name.starts_with("ppt/charts/chart") && name.ends_with(".xml") {
            d = xml.as_bytes().to_vec();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&d).expect("write");
    }
    deckcraft_pptx::import(&out.finish().expect("finish").into_inner()).expect("import")
}

fn render(p: &Presentation) -> Image {
    render_slide(p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn red(p: [u8; 4]) -> bool {
    p[0] > 200 && p[1] < 80 && p[2] < 80
}

/// x positions (points from the frame's left) of vertical red lines taller than 150 pt.
fn red_columns(img: &Image) -> Vec<f64> {
    let px = |v: f64| (v * SCALE) as u32;
    let (fx0, fx1) = (px(X0), px(X0 + W).min(img.width - 1));
    let (fy0, fy1) = (px(Y0), px(Y0 + H).min(img.height - 1));
    let mut hits = vec![];
    for x in fx0..fx1 {
        let (mut run, mut best) = (0u32, 0u32);
        for y in fy0..fy1 {
            if red(img.pixel(x, y)) {
                run += 1;
                best = best.max(run);
            } else {
                run = 0;
            }
        }
        if f64::from(best) / SCALE > 150.0 {
            hits.push(f64::from(x));
        }
    }
    // Neighbouring pixel columns are one line.
    let mut lines: Vec<Vec<f64>> = vec![];
    for x in hits {
        match lines.last_mut() {
            Some(l) if x - l.last().copied().unwrap_or(x) <= 1.0 => l.push(x),
            _ => lines.push(vec![x]),
        }
    }
    lines.iter().map(|l| (l.iter().sum::<f64>() / l.len() as f64 + 0.5) / SCALE - X0).collect()
}

fn evenly_spaced(xs: &[f64]) -> f64 {
    let gaps: Vec<f64> = xs.windows(2).map(|w| w[1] - w[0]).collect();
    let mean = gaps.iter().sum::<f64>() / gaps.len() as f64;
    for g in &gaps {
        assert!((g - mean).abs() <= 1.5, "uneven gridline spacing {gaps:?} (lines {xs:?})");
    }
    mean
}

#[test]
fn scatter_x_axis_gridlines_are_drawn_at_every_x_tick() {
    let xs = red_columns(&render(&import(&scatter_xml())));
    assert!(xs.len() >= 5, "vertical gridlines at the X ticks 0..3 by 0.5, found {xs:?}");
    evenly_spaced(&xs);
}

#[test]
fn category_axis_gridlines_are_drawn_at_category_boundaries() {
    let xs = red_columns(&render(&import(&column_xml(true))));
    assert!(xs.len() >= 3, "vertical gridlines between the 4 categories, found {xs:?}");
    let gap = evenly_spaced(&xs);
    // Four categories share the plot: from the first line to the last spans whole categories.
    let span = xs.last().copied().unwrap_or(0.0) - xs.first().copied().unwrap_or(0.0);
    let n = (span / gap).round();
    assert!((n * gap - span).abs() <= 1.5 && (2.0..=4.0).contains(&n), "lines {xs:?}");
}

#[test]
fn no_category_gridlines_without_the_element() {
    // Guard.
    let xs = red_columns(&render(&import(&column_xml(false))));
    assert!(xs.is_empty(), "{xs:?}");
}

#[test]
fn category_axis_gridlines_are_saved_back() {
    let p = import(&column_xml(true));
    // An edit drops the kept original part, so the chart is written from the model.
    let mut p = p;
    let s = std::sync::Arc::make_mut(&mut p.slides[0]);
    let ShapeKind::Chart(c) = &mut s.shapes.last_mut().expect("chart").kind else { panic!("chart") };
    c.raw = None;
    c.title = Some("Edited".into());
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut xml = String::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i).expect("entry");
        if f.name().starts_with("ppt/charts/chart") && f.name().ends_with(".xml") {
            f.read_to_string(&mut xml).expect("read");
        }
    }
    let cat = xml.split("<c:catAx>").nth(1).and_then(|s| s.split("</c:catAx>").next()).expect("a catAx");
    assert!(cat.contains("<c:majorGridlines>"), "catAx keeps its gridlines: {cat}");
    assert!(cat.contains("FF0000"), "with their own line: {cat}");
}
