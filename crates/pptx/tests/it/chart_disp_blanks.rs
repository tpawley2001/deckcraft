//! Blank points in a line chart follow `c:dispBlanksAs` (ECMA-376 Part 1 §21.2.2.42): `gap` breaks
//! the line at the blank, `span` joins the points either side, `zero` draws the blank as 0. A
//! method the chart type does not support falls back to that type's default (a stacked line chart
//! supports only `zero`). The value survives a save.

use std::io::{Cursor, Read, Write};

use deckcraft_engine::render::{RenderOpts, render_slide};
use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{Presentation, Shape, ShapeKind, defaults};

const NS: &str =
    r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

/// A one-series blue line chart without markers, values 40, 50, (blank), 50, 40 on a 0..60 axis.
fn chart_xml(grouping: &str, blanks: &str) -> String {
    let cats = ["A", "B", "C", "D", "E"].iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect::<String>();
    let vals =
        [(0, "40"), (1, "50"), (3, "50"), (4, "40")].iter().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect::<String>();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><c:chartSpace {NS}><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:lineChart><c:grouping val="{grouping}"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S</c:v></c:tx><c:spPr><a:ln w="28575"><a:solidFill><a:srgbClr val="1F3FBF"/></a:solidFill></a:ln></c:spPr><c:marker><c:symbol val="none"/></c:marker><c:cat><c:strLit><c:ptCount val="5"/>{cats}</c:strLit></c:cat><c:val><c:numLit><c:ptCount val="5"/>{vals}</c:numLit></c:val><c:smooth val="0"/></c:ser><c:marker val="1"/><c:axId val="1"/><c:axId val="2"/></c:lineChart><c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:tickLblPos val="nextTo"/><c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="60"/><c:min val="0"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/>{blanks}</c:chart></c:chartSpace>"#
    )
}

fn blanks(v: &str) -> String {
    format!(r#"<c:dispBlanksAs val="{v}"/>"#)
}

/// The package bytes of a deck whose one chart part is `xml`.
fn package(xml: &str) -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    let layout = defaults::layout_of_kind(&p, deckcraft_model::LayoutType::Blank).unwrap_or_default();
    let mut s = defaults::new_slide(&mut p, layout).expect("slide");
    s.shapes.push(Shape {
        xfrm: Some(Xfrm::new(40.0, 40.0, 600.0, 400.0)),
        kind: ShapeKind::Chart(Box::new(Chart::sample(ChartType::Line))),
        ..Default::default()
    });
    p.slides = vec![std::sync::Arc::new(s)];
    replace_chart(&deckcraft_pptx::export(&p).expect("export"), Some(xml)).0
}

/// Rewrites (when `xml` is given) and returns the package with the chart part's text.
fn replace_chart(pkg: &[u8], xml: Option<&str>) -> (Vec<u8>, String) {
    let mut z = zip::ZipArchive::new(Cursor::new(pkg.to_vec())).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut part = None;
    for i in 0..z.len() {
        let mut f = z.by_index(i).expect("entry");
        let name = f.name().to_string();
        let mut d = vec![];
        f.read_to_end(&mut d).expect("read");
        if name.starts_with("ppt/charts/chart") && name.ends_with(".xml") {
            if let Some(x) = xml {
                d = x.as_bytes().to_vec();
            }
            part = Some(String::from_utf8_lossy(&d).into_owned());
        }
        out.start_file(name, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&d).expect("write");
    }
    (out.finish().expect("finish").into_inner(), part.expect("the deck has a chart part"))
}

fn import(xml: &str) -> Presentation {
    deckcraft_pptx::import(&package(xml)).expect("import")
}

fn is_bluish(q: [u8; 4]) -> bool {
    let (r, g, b) = (q[0] as i32, q[1] as i32, q[2] as i32);
    b > r.max(g) + 30
}

/// For each image column, the lowest (largest y) blue pixel, if any.
fn blue_columns(p: &Presentation) -> Vec<Option<u32>> {
    let img = render_slide(p, 0, &RenderOpts { scale: 2.0, ..Default::default() });
    (0..img.width).map(|x| (0..img.height).filter(|y| is_bluish(img.pixel(x, *y))).max()).collect()
}

/// Runs of adjacent columns holding the series line: 1 when the line is unbroken, 2 when it breaks.
fn runs(cols: &[Option<u32>]) -> usize {
    let hit: Vec<bool> = cols.iter().map(Option::is_some).collect();
    hit.windows(2).filter(|p| p[1] && !p[0]).count() + usize::from(hit.first() == Some(&true))
}

fn lowest(cols: &[Option<u32>]) -> u32 {
    cols.iter().flatten().copied().max().expect("the line is drawn")
}

#[test]
fn gap_breaks_the_line_at_a_blank_point() {
    let cols = blue_columns(&import(&chart_xml("standard", &blanks("gap"))));
    assert_eq!(runs(&cols), 2, "the line stops before the blank and starts again after it");
}

#[test]
fn span_joins_the_points_either_side_of_a_blank() {
    let cols = blue_columns(&import(&chart_xml("standard", &blanks("span"))));
    assert_eq!(runs(&cols), 1, "one unbroken line");
}

#[test]
fn zero_draws_a_blank_point_at_zero() {
    let span = blue_columns(&import(&chart_xml("standard", &blanks("span"))));
    let zero = blue_columns(&import(&chart_xml("standard", &blanks("zero"))));
    assert_eq!(runs(&zero), 1, "one unbroken line");
    // Every real value is 40 or more on a 0..60 axis: only a dip to 0 reaches the bottom of the plot.
    assert!(lowest(&zero) > lowest(&span) + 100, "the line dips to 0 at the blank: {} vs {}", lowest(&zero), lowest(&span));
}

#[test]
fn a_stacked_line_chart_draws_gap_as_zero() {
    // A stacked line chart supports only `zero`; any other value falls back to it.
    let span = blue_columns(&import(&chart_xml("standard", &blanks("span"))));
    let stacked = blue_columns(&import(&chart_xml("stacked", &blanks("gap"))));
    assert_eq!(runs(&stacked), 1, "no break in a stacked line");
    assert!(lowest(&stacked) > lowest(&span) + 100, "the stacked line dips to 0 at the blank");
}

#[test]
fn the_value_survives_a_save() {
    for v in ["gap", "span", "zero"] {
        let p = import(&chart_xml("standard", &blanks(v)));
        let (_, part) = replace_chart(&deckcraft_pptx::export(&p).expect("export"), None);
        assert!(part.contains(&format!(r#"<c:dispBlanksAs val="{v}"/>"#)), "{v} is written back: {part}");
    }
}
