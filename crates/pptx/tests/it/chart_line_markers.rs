//! Line-chart markers as PowerPoint draws them: a series whose `c:spPr/a:ln` has `a:noFill` draws
//! markers only (no connecting line); `c:marker/c:spPr` gives the markers their own interior and
//! outline; `c:dPt/c:marker` hides (`symbol none`) or restyles one point's marker (ECMA-376 Part 1
//! §21.2.2.52, §21.2.2.106). Measured from PowerPoint's PDF of a combo chart with such a series:
//! no line, FF0000 circles outlined in accent 4 at lumMod 50 %, and no marker on the dPt points.

use std::io::{Cursor, Read, Write};

use deckcraft_engine::render::{RenderOpts, render_slide};
use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{Presentation, Shape, ShapeKind, defaults};

const NS: &str =
    r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

/// A one-series line chart, values 10, 50, 10, 50, 10, with `ser` spliced into `c:ser` after `c:tx`.
fn chart_xml(ser: &str) -> String {
    let pts = |vals: &[&str]| vals.iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect::<String>();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><c:chartSpace {NS}><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:lineChart><c:grouping val="standard"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S</c:v></c:tx>{ser}<c:cat><c:strLit><c:ptCount val="5"/>{}</c:strLit></c:cat><c:val><c:numLit><c:ptCount val="5"/>{}</c:numLit></c:val><c:smooth val="0"/></c:ser><c:marker val="1"/><c:axId val="1"/><c:axId val="2"/></c:lineChart><c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:tickLblPos val="nextTo"/><c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/><c:max val="60"/><c:min val="0"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#,
        pts(&["A", "B", "C", "D", "E"]),
        pts(&["10", "50", "10", "50", "10"]),
    )
}

const NO_LINE: &str = r#"<c:spPr><a:ln w="28575"><a:noFill/></a:ln></c:spPr>"#;
const BLUE_LINE: &str = r#"<c:spPr><a:ln w="28575"><a:solidFill><a:srgbClr val="1F3FBF"/></a:solidFill></a:ln></c:spPr>"#;
const NO_MARKER: &str = r#"<c:marker><c:symbol val="none"/></c:marker>"#;
/// Circles 20 pt across, red inside, a 1.5 pt green (00B050) outline.
const RED_MARKER: &str = r#"<c:marker><c:symbol val="circle"/><c:size val="20"/><c:spPr><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:ln w="19050"><a:solidFill><a:srgbClr val="00B050"/></a:solidFill></a:ln></c:spPr></c:marker>"#;

fn hide(idx: usize) -> String {
    format!(r#"<c:dPt><c:idx val="{idx}"/><c:marker><c:symbol val="none"/></c:marker></c:dPt>"#)
}

/// A deck whose one chart part is `xml`: a line chart is exported, its chart part replaced, and
/// the package imported again.
fn import(xml: &str) -> Presentation {
    let mut p = defaults::new_presentation(None);
    let layout = defaults::layout_of_kind(&p, deckcraft_model::LayoutType::Blank).unwrap_or_default();
    let mut s = defaults::new_slide(&mut p, layout).expect("slide");
    s.shapes.push(Shape {
        xfrm: Some(Xfrm::new(40.0, 40.0, 600.0, 400.0)),
        kind: ShapeKind::Chart(Box::new(Chart::sample(ChartType::LineMarkers))),
        ..Default::default()
    });
    p.slides = vec![std::sync::Arc::new(s)];
    let mut z = zip::ZipArchive::new(Cursor::new(deckcraft_pptx::export(&p).expect("export"))).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut replaced = false;
    for i in 0..z.len() {
        let mut f = z.by_index(i).expect("entry");
        let name = f.name().to_string();
        let mut d = vec![];
        f.read_to_end(&mut d).expect("read");
        if name.starts_with("ppt/charts/chart") && name.ends_with(".xml") {
            d = xml.as_bytes().to_vec();
            replaced = true;
        }
        out.start_file(name, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&d).expect("write");
    }
    assert!(replaced, "the exported deck has a chart part");
    deckcraft_pptx::import(&out.finish().expect("finish").into_inner()).expect("import")
}

fn chart(p: &Presentation) -> &Chart {
    p.slides[0].shapes.iter().find_map(|s| if let ShapeKind::Chart(c) = &s.kind { Some(c.as_ref()) } else { None }).expect("chart")
}

/// Pixels of the slide at 2 px/pt.
fn pixels(p: &Presentation) -> (u32, u32, Vec<[u8; 4]>) {
    let img = render_slide(p, 0, &RenderOpts { scale: 2.0, ..Default::default() });
    let px = (0..img.height).flat_map(|y| (0..img.width).map(move |x| (x, y))).map(|(x, y)| img.pixel(x, y)).collect();
    (img.width, img.height, px)
}

fn is_red(q: [u8; 4]) -> bool {
    q[0] > 220 && q[1] < 40 && q[2] < 40
}
fn is_green(q: [u8; 4]) -> bool {
    q[0] < 50 && q[1] > 140 && q[2] > 50 && q[2] < 120
}
fn is_pure_blue(q: [u8; 4]) -> bool {
    q[0] < 40 && q[1] < 40 && q[2] > 210
}
/// Blue-dominant and saturated: the series line colour 1F3FBF or any theme blue, never a blend of
/// red, green and white.
fn is_bluish(q: [u8; 4]) -> bool {
    let (r, g, b) = (q[0] as i32, q[1] as i32, q[2] as i32);
    b > r.max(g) + 30
}

fn count(px: &[[u8; 4]], f: fn([u8; 4]) -> bool) -> usize {
    px.iter().filter(|q| f(**q)).count()
}

/// Runs of adjacent image columns that hold at least `min` pixels matching `f`: one per marker.
fn column_runs(w: u32, h: u32, px: &[[u8; 4]], f: fn([u8; 4]) -> bool, min: usize) -> usize {
    let hit: Vec<bool> = (0..w).map(|x| (0..h).filter(|y| f(px[(*y * w + x) as usize])).count() >= min).collect();
    hit.windows(2).filter(|p| p[1] && !p[0]).count() + usize::from(hit.first() == Some(&true))
}

#[test]
fn reads_marker_format_and_point_markers() {
    let p = import(&chart_xml(&format!("{NO_LINE}{RED_MARKER}{}{}", hide(1), hide(3))));
    let s = &chart(&p).series[0];
    assert!(matches!(s.line.as_ref().and_then(|l| l.fill.as_ref()), Some(deckcraft_model::Fill::None)), "line noFill: {:?}", s.line);
    assert!(s.marker_fill.is_some(), "c:marker/c:spPr fill is read");
    let ml = s.marker_line.as_ref().expect("c:marker/c:spPr/a:ln is read");
    assert_eq!(ml.width, Some(1.5));
    let hidden: Vec<usize> = s.point_markers.iter().filter(|(_, m)| m.symbol.as_deref() == Some("none")).map(|(i, _)| *i).collect();
    assert_eq!(hidden, [1, 3]);
}

#[test]
fn a_line_with_no_fill_draws_no_connecting_line() {
    let (_, _, px) = pixels(&import(&chart_xml(&format!("{NO_LINE}{NO_MARKER}"))));
    assert_eq!(count(&px, is_bluish), 0, "no line, no markers: nothing coloured in the plot");
    // Guard: the same series with a blue line draws it.
    let (_, _, px) = pixels(&import(&chart_xml(&format!("{BLUE_LINE}{NO_MARKER}"))));
    assert!(count(&px, is_bluish) > 500, "the blue line is drawn");
}

#[test]
fn markers_take_their_own_fill_and_outline() {
    let (w, h, px) = pixels(&import(&chart_xml(&format!("{NO_LINE}{RED_MARKER}"))));
    assert_eq!(column_runs(w, h, &px, is_red, 4), 5, "five red marker interiors");
    assert!(count(&px, is_green) > 100, "green marker outlines");
    assert_eq!(count(&px, is_bluish), 0, "neither markers nor a line in the series colour");
}

#[test]
fn a_point_marker_with_symbol_none_is_hidden() {
    let (w, h, px) = pixels(&import(&chart_xml(&format!("{NO_LINE}{RED_MARKER}{}{}", hide(1), hide(3)))));
    assert_eq!(column_runs(w, h, &px, is_red, 4), 3, "points 1 and 3 have no marker");
    // Guard: hiding no point keeps all five.
    let (w, h, px) = pixels(&import(&chart_xml(&format!("{NO_LINE}{RED_MARKER}"))));
    assert_eq!(column_runs(w, h, &px, is_red, 4), 5);
}

#[test]
fn a_point_marker_overrides_the_series_fill() {
    let blue = r#"<c:dPt><c:idx val="2"/><c:marker><c:symbol val="circle"/><c:size val="20"/><c:spPr><a:solidFill><a:srgbClr val="0000FF"/></a:solidFill></c:spPr></c:marker></c:dPt>"#;
    let (w, h, px) = pixels(&import(&chart_xml(&format!("{NO_LINE}{RED_MARKER}{blue}"))));
    assert_eq!(column_runs(w, h, &px, is_red, 4), 4, "four red markers");
    assert_eq!(column_runs(w, h, &px, is_pure_blue, 4), 1, "point 2 is blue");
}

#[test]
fn marker_format_survives_a_round_trip() {
    let mut first = import(&chart_xml(&format!("{NO_LINE}{RED_MARKER}{}{}", hide(1), hide(3))));
    // An edited value, so the chart part is written from the model rather than kept as read.
    let sl = std::sync::Arc::make_mut(&mut first.slides[0]);
    let c = sl.shapes.iter_mut().find_map(|s| if let ShapeKind::Chart(c) = &mut s.kind { Some(c) } else { None }).expect("chart");
    c.series[0].values[0] = Some(20.0);
    let bytes = deckcraft_pptx::export(&first).expect("export");
    let mut z = zip::ZipArchive::new(Cursor::new(bytes.clone())).expect("zip");
    let mut xml = String::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i).expect("entry");
        if f.name().starts_with("ppt/charts/chart") && f.name().ends_with(".xml") {
            f.read_to_string(&mut xml).expect("read");
        }
    }
    assert!(xml.contains("<c:v>20</c:v>"), "the chart part is written from the model");
    assert!(xml.contains("FF0000"), "marker fill written");
    assert!(xml.contains("00B050"), "marker outline written");
    assert_eq!(xml.matches("<c:dPt>").count(), 2, "one c:dPt per hidden point");
    let second = deckcraft_pptx::import(&bytes).expect("import");
    let (a, b) = (&chart(&first).series[0], &chart(&second).series[0]);
    assert_eq!(a.marker_fill, b.marker_fill);
    assert_eq!(a.marker_line, b.marker_line);
    assert_eq!(a.point_markers, b.point_markers);
    assert_eq!(a.line, b.line);
}
