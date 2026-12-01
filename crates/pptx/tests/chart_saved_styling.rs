//! A chart made here is saved with the gridline, axis and text styling it is drawn with, so
//! PowerPoint (whose defaults are black lines and 10 pt text) draws it the same; a chart read from
//! a file keeps the styling its file gave, or none (ECMA-376 Part 1 §21.2.2).

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_engine::render::{RenderOpts, render_slide};
use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};

const FRAME: (f64, f64, f64, f64) = (40.0, 40.0, 440.0, 330.0);

fn deck(chart: Chart) -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let (x, y, w, h) = FRAME;
    let mut shape = Shape { id: ShapeId(p.alloc_id().expect("id")), name: "Chart".into(), xfrm: Some(Xfrm::new(x, y, w, h)), ..Default::default() };
    shape.kind = ShapeKind::Chart(Box::new(chart));
    slide.shapes.push(shape);
    p.slides.push(Arc::new(slide));
    p
}

fn new_bar_chart() -> Chart {
    let mut c = Chart::sample(ChartType::Column);
    c.title = Some("Sales".into());
    c.gridlines = true;
    c
}

/// The chart parts of a saved package.
fn chart_parts(bytes: &[u8]) -> Vec<String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut parts = vec![];
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("entry");
        let name = entry.name().to_string();
        if name.starts_with("ppt/charts/chart") && name.ends_with(".xml") {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).expect("read");
            parts.push(xml);
        }
    }
    parts
}

fn saved_chart_xml(p: &Presentation) -> String {
    let parts = chart_parts(&deckcraft_pptx::export(p).expect("export"));
    assert_eq!(parts.len(), 1, "one chart part");
    parts.into_iter().next().unwrap_or_default()
}

fn between<'a>(xml: &'a str, open: &str, close: &str) -> &'a str {
    let start = xml.find(open).unwrap_or_else(|| panic!("{open} in {xml}"));
    let end = xml[start..].find(close).map_or(xml.len(), |e| start + e);
    &xml[start..end]
}

/// `deck(new_bar_chart())` saved, with its chart part replaced by `xml`, and opened again.
fn with_chart_part(xml: &str) -> Presentation {
    let bytes = deckcraft_pptx::export(&deck(new_bar_chart())).expect("export");
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("entry");
        let name = entry.name().to_string();
        let mut data = vec![];
        entry.read_to_end(&mut data).expect("read");
        if name.starts_with("ppt/charts/chart") && name.ends_with(".xml") {
            data = xml.as_bytes().to_vec();
        }
        out.start_file(&name, opts).expect("start");
        out.write_all(&data).expect("write");
    }
    deckcraft_pptx::import(&out.finish().expect("finish").into_inner()).expect("import")
}

fn chart_mut(p: &mut Presentation) -> &mut Chart {
    Arc::make_mut(&mut p.slides[0])
        .shapes
        .iter_mut()
        .find_map(|s| match &mut s.kind {
            ShapeKind::Chart(c) => Some(c.as_mut()),
            _ => None,
        })
        .expect("a chart")
}

/// A column chart part as another application writes it, with `grid` as its major gridlines.
fn foreign_part(grid: &str) -> String {
    let val = r#"<c:val><c:numLit><c:ptCount val="3"/><c:pt idx="0"><c:v>4</c:v></c:pt><c:pt idx="1"><c:v>2</c:v></c:pt><c:pt idx="2"><c:v>3</c:v></c:pt></c:numLit></c:val>"#;
    let cat = r#"<c:cat><c:strLit><c:ptCount val="3"/><c:pt idx="0"><c:v>A</c:v></c:pt><c:pt idx="1"><c:v>B</c:v></c:pt><c:pt idx="2"><c:v>C</c:v></c:pt></c:strLit></c:cat>"#;
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S</c:v></c:tx>{cat}{val}</c:ser><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/>{grid}<c:numFmt formatCode="General" sourceLinked="1"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#
    )
}

#[test]
fn new_chart_saves_its_drawn_styling() {
    let xml = saved_chart_xml(&deck(new_bar_chart()));
    let grid = between(&xml, "<c:majorGridlines>", "</c:majorGridlines>");
    assert!(grid.contains(r#"<a:ln w="9525"><a:solidFill><a:srgbClr val="D9D9D9"/></a:solidFill></a:ln>"#), "{grid}");
    let val_ax = between(&xml, "<c:valAx>", "</c:valAx>");
    assert!(val_ax.contains("<a:ln><a:noFill/></a:ln>"), "no value axis line is drawn: {val_ax}");
    assert!(val_ax.contains(r#"<a:schemeClr val="tx1"><a:lumMod val="65000"/><a:lumOff val="35000"/></a:schemeClr>"#), "{val_ax}");
    // The labels' size is the frame-scaled one the chart is drawn at, not PowerPoint's 10 pt.
    let (_, _, w, h) = FRAME;
    let label_sz = format!(r#"sz="{}""#, ((w.min(h) / 22.0).clamp(7.0, 18.0) * 100.0).round() as i64);
    assert!(label_sz != r#"sz="1000""#, "guard: the frame gives a size other than 10 pt");
    assert!(val_ax.contains(&label_sz), "{label_sz} in {val_ax}");
    assert!(between(&xml, "<c:catAx>", "</c:catAx>").contains(&label_sz), "{xml}");
    let title = between(&xml, "<c:title>", "</c:title>");
    assert!(title.contains(r#"<a:rPr lang="en-US" sz="1800""#), "the title run at the drawn 18 pt: {title}");
}

#[test]
fn imported_gridline_line_is_kept_on_a_rebuild() {
    let red = r#"<c:majorGridlines><c:spPr><a:ln w="19050"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln></c:spPr></c:majorGridlines>"#;
    let part = foreign_part(red);
    let mut p = with_chart_part(&part);
    assert_eq!(saved_chart_xml(&p), part, "an unchanged imported chart goes back byte for byte");
    chart_mut(&mut p).series[0].values[0] = Some(5.0);
    let xml = saved_chart_xml(&p);
    assert_ne!(xml, part, "guard: the edited chart is rebuilt");
    let grid = between(&xml, "<c:majorGridlines>", "</c:majorGridlines>");
    assert!(grid.contains(r#"<a:ln w="19050"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln>"#), "{grid}");
    assert!(!xml.contains("D9D9D9"), "{xml}");
}

#[test]
fn imported_chart_without_gridline_styling_is_not_restyled() {
    let part = foreign_part("<c:majorGridlines/>");
    let mut p = with_chart_part(&part);
    chart_mut(&mut p).series[0].values[0] = Some(5.0);
    let xml = saved_chart_xml(&p);
    assert_ne!(xml, part, "guard: the edited chart is rebuilt");
    assert!(xml.contains("<c:majorGridlines/>"), "{xml}");
    assert!(!xml.contains("D9D9D9") && !xml.contains("<a:noFill/>") && !xml.contains("lumMod"), "{xml}");
    assert!(!xml.contains("sz="), "no text size the file did not give: {xml}");
}

/// The gridlines drawn in the chart frame (at 2 px/pt): their rows' tones, top to bottom, in a
/// column between the bars that crosses all of them. Equal tones mean the same count, width
/// and colour, wherever the plot sits.
fn gridline_profile(p: &Presentation) -> Vec<u8> {
    let img = render_slide(p, 0, &RenderOpts { scale: 2.0, ..Default::default() });
    let (x, y, w, h) = FRAME;
    let (x0, x1) = ((x * 2.0) as u32, (((x + w) * 2.0) as u32).min(img.width));
    let (y0, y1) = ((y * 2.0) as u32, (((y + h) * 2.0) as u32).min(img.height));
    let grey = |px: [u8; 4]| px[0] == px[1] && px[1] == px[2] && (0xC0..0xF8).contains(&px[0]);
    let rows: Vec<u32> = (y0..y1).filter(|&yy| (x0..x1).filter(|&xx| grey(img.pixel(xx, yy))).count() as u32 > (x1 - x0) / 3).collect();
    // The middle such column: away from the lines' anti-aliased ends.
    let cols: Vec<u32> = (x0..x1).filter(|&xx| rows.iter().all(|&yy| grey(img.pixel(xx, yy)))).collect();
    cols.get(cols.len() / 2).map(|&xx| rows.iter().map(|&yy| img.pixel(xx, yy)[0]).collect()).unwrap_or_default()
}

#[test]
fn saved_new_chart_draws_the_same_gridlines_after_reopening() {
    let mut chart = new_bar_chart();
    chart.title = None;
    chart.legend = None;
    let before = deck(chart);
    let after = deckcraft_pptx::import(&deckcraft_pptx::export(&before).expect("export")).expect("import");
    let drawn = gridline_profile(&before);
    assert!(!drawn.is_empty(), "guard: the new chart draws grey gridlines");
    assert_eq!(gridline_profile(&after), drawn, "the same gridlines after a save and reopen");
}
