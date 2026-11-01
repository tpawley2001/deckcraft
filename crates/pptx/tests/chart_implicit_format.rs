//! A chart part without its own gridline, axis or text formatting draws PowerPoint's implicit
//! defaults: #868686 gridlines and axis lines (0.75 pt) and black labels. Explicit formatting in
//! the file wins, and charts DeckCraft makes keep their own look.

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
        Shape { id: ShapeId(p.alloc_id().expect("id")), name: "Bars".into(), xfrm: Some(Xfrm::new(40.0, 40.0, 400.0, 300.0)), ..Default::default() };
    let mut chart = Chart::sample(ChartType::Column);
    chart.title = None;
    shape.kind = ShapeKind::Chart(Box::new(chart));
    slide.shapes.push(shape);
    p.slides.push(Arc::new(slide));
    p
}

/// A minimal clustered column chart in the style older writers produce. `grid` goes inside
/// `c:majorGridlines`, `axis` inside each axis (before `c:crossAx`), `txpr_fill` inside `a:defRPr`.
fn chart_xml(grid: &str, axis: &str, txpr_fill: &str) -> String {
    let pts = |vals: &[&str]| -> String { vals.iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect() };
    let txpr = format!(
        r#"<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1000">{txpr_fill}</a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>"#
    );
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>Sales</c:v></c:tx><c:cat><c:strLit><c:ptCount val="4"/>{cats}</c:strLit></c:cat><c:val><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="4"/>{vals}</c:numLit></c:val></c:ser><c:axId val="1001"/><c:axId val="1002"/></c:barChart><c:catAx><c:axId val="1001"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:axPos val="b"/><c:tickLblPos val="nextTo"/>{axis}{txpr}<c:crossAx val="1002"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/></c:catAx><c:valAx><c:axId val="1002"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:axPos val="l"/><c:majorGridlines>{grid}</c:majorGridlines><c:numFmt formatCode="General" sourceLinked="1"/><c:tickLblPos val="nextTo"/>{axis}{txpr}<c:crossAx val="1001"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx></c:plotArea><c:legend><c:legendPos val="r"/>{txpr}</c:legend><c:plotVisOnly val="1"/></c:chart>{txpr}</c:chartSpace>"#,
        cats = pts(&["North", "South", "East", "West"]),
        vals = pts(&["4.3", "2.5", "3.5", "4.5"]),
    )
}

/// Export the deck, replace its chart part by `xml` and import it again.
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

struct Counts {
    /// Pixels within 6 of RGB 134,134,134 (PowerPoint's implicit line colour).
    implicit_grey: usize,
    /// Pixels within 4 of D9D9D9 (the 2013+ gridline colour).
    light_grey: usize,
    /// Pixels darker than 40 in every channel (black text).
    black: usize,
}

/// Render at 4 px per point (a 0.75 pt line is 3 px, so its core pixels are the line colour).
fn counts(p: &Presentation) -> Counts {
    let img = render_slide(p, 0, &RenderOpts { scale: 4.0, ..Default::default() });
    let near = |px: &[u8], c: u8, tol: u8| px[..3].iter().all(|v| v.abs_diff(c) <= tol);
    let mut out = Counts { implicit_grey: 0, light_grey: 0, black: 0 };
    for px in img.pixels.as_chunks::<4>().0 {
        if near(px, 134, 6) {
            out.implicit_grey += 1;
        }
        if near(px, 0xD9, 4) {
            out.light_grey += 1;
        }
        if px[..3].iter().all(|v| *v < 40) {
            out.black += 1;
        }
    }
    out
}

#[test]
fn unformatted_chart_draws_powerpoints_implicit_lines_and_black_text() {
    let c = counts(&with_chart_part(&chart_xml("", "", "")));
    // Six value gridlines and two axis lines across a ~1300 px plot, 3 px thick: far above 6000.
    assert!(c.implicit_grey > 6000, "implicit #868686 gridlines and axis lines: {}", c.implicit_grey);
    assert!(c.light_grey < 2000, "no 2013-style D9D9D9 gridlines: {}", c.light_grey);
    assert!(c.black > 200, "tick labels and legend in black: {}", c.black);
}

#[test]
fn explicit_gridline_and_text_formatting_in_the_file_wins() {
    let grid = r#"<c:spPr><a:ln w="9525"><a:solidFill><a:srgbClr val="D9D9D9"/></a:solidFill></a:ln></c:spPr>"#;
    let axis = r#"<c:spPr><a:ln><a:noFill/></a:ln></c:spPr>"#;
    let fill = r#"<a:solidFill><a:srgbClr val="595959"/></a:solidFill>"#;
    let c = counts(&with_chart_part(&chart_xml(grid, axis, fill)));
    assert!(c.light_grey > 6000, "the file's D9D9D9 gridlines: {}", c.light_grey);
    assert!(c.implicit_grey < 2000, "no implicit lines when the file formats them: {}", c.implicit_grey);
    assert_eq!(c.black, 0, "the file's 595959 text, not black");
}

#[test]
fn charts_deckcraft_makes_keep_their_look() {
    let c = counts(&chart_deck());
    assert!(c.implicit_grey < 2000, "no implicit #868686 lines on a new chart: {}", c.implicit_grey);
    assert_eq!(c.black, 0, "new charts keep their grey text");
}

#[test]
fn explicit_lines_survive_a_rebuilt_save() {
    let grid = r#"<c:spPr><a:ln w="9525"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln></c:spPr>"#;
    let mut p = with_chart_part(&chart_xml(grid, "", ""));
    // Edit the chart so the writer rebuilds its XML instead of keeping the raw part.
    for sh in &mut Arc::make_mut(&mut p.slides[0]).shapes {
        if let ShapeKind::Chart(c) = &mut sh.kind {
            c.raw = None;
            c.series[0].values[0] = Some(5.0);
        }
    }
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut xml = String::new();
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).expect("entry");
        if e.name().starts_with("ppt/charts/chart") && e.name().ends_with(".xml") && !e.name().contains("_rels") {
            e.read_to_string(&mut xml).expect("read");
        }
    }
    let after = xml.split("<c:majorGridlines").nth(1).expect("gridlines written");
    // `<c:majorGridlines/>` has no formatting at all.
    let grid_xml = if after.starts_with("/>") { "" } else { after.split("</c:majorGridlines>").next().unwrap_or("") };
    assert!(grid_xml.contains("FF0000"), "gridline colour kept: {grid_xml}");
}
