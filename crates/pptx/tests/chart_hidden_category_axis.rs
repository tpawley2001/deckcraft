//! A category axis whose labels are hidden (`c:tickLblPos val="none"`, ECMA-376 Part 1 §21.2.2.207,
//! or `c:delete val="1"`) draws no labels, as PowerPoint draws python-pptx's `cht-chart-type` deck
//! (slides 2-3), and keeps them hidden on save. The value axis is deleted in every case here, so any
//! dark ink in the chart frame is a category label.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_engine::render::{RenderOpts, render_slide};
use deckcraft_geom::Xfrm;
use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};

/// A two-series bar/column chart part with `cat_ax` as the category axis' label settings.
fn bar_xml(dir: &str, cat_ax: &str) -> String {
    let val = r#"<c:val><c:numLit><c:ptCount val="4"/><c:pt idx="0"><c:v>4.3</c:v></c:pt><c:pt idx="1"><c:v>2.5</c:v></c:pt><c:pt idx="2"><c:v>3.5</c:v></c:pt><c:pt idx="3"><c:v>4.5</c:v></c:pt></c:numLit></c:val>"#;
    let cat = r#"<c:cat><c:strLit><c:ptCount val="4"/><c:pt idx="0"><c:v>Category 1</c:v></c:pt><c:pt idx="1"><c:v>Category 2</c:v></c:pt><c:pt idx="2"><c:v>Category 3</c:v></c:pt><c:pt idx="3"><c:v>Category 4</c:v></c:pt></c:strLit></c:cat>"#;
    let ser: String =
        (0..2).map(|i| format!(r#"<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx><c:v>S{i}</c:v></c:tx>{cat}{val}</c:ser>"#)).collect();
    let (cat_pos, val_pos) = if dir == "bar" { ("l", "b") } else { ("b", "l") };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:barChart><c:barDir val="{dir}"/><c:grouping val="clustered"/><c:varyColors val="0"/>{ser}<c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="{cat_pos}"/><c:majorTickMark val="none"/><c:minorTickMark val="none"/>{cat_ax}<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1800"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr><c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="1"/><c:axPos val="{val_pos}"/><c:numFmt formatCode="General" sourceLinked="1"/><c:tickLblPos val="nextTo"/><c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#
    )
}

const NONE: &str = r#"<c:tickLblPos val="none"/>"#;
const NEXT_TO: &str = r#"<c:tickLblPos val="nextTo"/>"#;

/// Dark (label) pixels inside the chart frame (40, 40, 480 x 320 pt) at 2 px/pt, leaving out axis
/// lines: any row or column that is dark over more than a third of the frame is a line, not text.
fn dark_ink(p: &Presentation) -> usize {
    let img = render_slide(p, 0, &RenderOpts { scale: 2.0, ..Default::default() });
    let (x0, x1, y0, y1) = (80u32, 1040u32.min(img.width), 80u32, 720u32.min(img.height));
    let dark = |x: u32, y: u32| {
        let [r, g, b, _] = img.pixel(x, y);
        r < 90 && g < 90 && b < 90
    };
    let line_rows: Vec<u32> = (y0..y1).filter(|&y| (x0..x1).filter(|&x| dark(x, y)).count() as u32 > (x1 - x0) / 3).collect();
    let line_cols: Vec<u32> = (x0..x1).filter(|&x| (y0..y1).filter(|&y| dark(x, y)).count() as u32 > (y1 - y0) / 3).collect();
    let mut n = 0;
    for y in (y0..y1).filter(|y| !line_rows.contains(y)) {
        for x in (x0..x1).filter(|x| !line_cols.contains(x)) {
            if dark(x, y) {
                n += 1;
            }
        }
    }
    n
}

#[test]
fn hidden_column_category_labels_draw_nothing() {
    let shown = dark_ink(&with_chart_part(&bar_xml("col", NEXT_TO)));
    assert!(shown > 50, "guard: nextTo labels are drawn ({shown} dark px)");
    let hidden = dark_ink(&with_chart_part(&bar_xml("col", NONE)));
    assert!(hidden <= 5, "tickLblPos none: {hidden} dark px of category labels");
}

#[test]
fn hidden_bar_category_labels_draw_nothing() {
    let hidden = dark_ink(&with_chart_part(&bar_xml("bar", NONE)));
    assert!(hidden <= 5, "tickLblPos none on a bar chart: {hidden} dark px");
}

#[test]
fn deleted_category_axis_draws_no_labels() {
    let xml = bar_xml("col", NEXT_TO).replacen(r#"<c:delete val="0"/>"#, r#"<c:delete val="1"/>"#, 1);
    let hidden = dark_ink(&with_chart_part(&xml));
    assert!(hidden <= 5, "deleted category axis: {hidden} dark px");
}

#[test]
fn hidden_category_labels_stay_hidden_after_an_edited_save() {
    let mut p = with_chart_part(&bar_xml("col", NONE));
    for s in &mut Arc::make_mut(&mut p.slides[0]).shapes {
        if let ShapeKind::Chart(c) = &mut s.kind {
            c.series[0].values[0] = Some(5.0);
        }
    }
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut found = false;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("entry");
        let name = entry.name().to_string();
        if name.starts_with("ppt/charts/chart") && name.ends_with(".xml") {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).expect("read");
            let cat_ax = &xml[xml.find("<c:catAx>").expect("catAx")..xml.find("</c:catAx>").expect("catAx end")];
            assert!(cat_ax.contains(r#"<c:tickLblPos val="none"/>"#), "{cat_ax}");
            found = true;
        }
    }
    assert!(found, "a chart part was written");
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

#[allow(dead_code)]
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
