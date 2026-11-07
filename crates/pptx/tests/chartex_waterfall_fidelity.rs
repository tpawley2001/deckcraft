//! Office 2016 waterfall charts (`cx:chartSpace`, `layoutId="waterfall"`): the gap between bars
//! (`cx:catScaling@gapWidth`), connector lines (`cx:visibility@connectorLines`), category axis
//! tick labels without category data, and the default text sizes of the chart's style part
//! (`cs:chartStyle`, `cs:defRPr@sz`).

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Presentation, ShapeKind, defaults};

const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex""#;

/// A four-point waterfall; `cat` puts a category dimension in, `layout` goes before the
/// subtotals in `cx:layoutPr`, `cat_axis` is the category axis' content.
fn waterfall_cx(cat: bool, layout: &str, cat_axis: &str) -> String {
    let cats = if cat {
        r#"<cx:strDim type="cat"><cx:f>Sheet1!$A$2:$A$5</cx:f><cx:lvl ptCount="4"><cx:pt idx="0">Start</cx:pt><cx:pt idx="1">Up</cx:pt><cx:pt idx="2">Down</cx:pt><cx:pt idx="3">End</cx:pt></cx:lvl></cx:strDim>"#
    } else {
        ""
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cx:chartSpace {NS}><cx:chartData><cx:data id="0">{cats}<cx:numDim type="val"><cx:f>Sheet1!$B$2:$B$5</cx:f><cx:lvl ptCount="4" formatCode="General"><cx:pt idx="0">100</cx:pt><cx:pt idx="1">30</cx:pt><cx:pt idx="2">-20</cx:pt><cx:pt idx="3">110</cx:pt></cx:lvl></cx:numDim></cx:data></cx:chartData><cx:chart><cx:title pos="t" align="ctr" overlay="0"><cx:tx><cx:txData><cx:v>Flow</cx:v></cx:txData></cx:tx></cx:title><cx:plotArea><cx:plotAreaRegion><cx:series layoutId="waterfall" uniqueId="{{1}}"><cx:tx><cx:txData><cx:v>Amount</cx:v></cx:txData></cx:tx><cx:dataLabels pos="outEnd"><cx:visibility seriesName="0" categoryName="0" value="1"/></cx:dataLabels><cx:dataId val="0"/><cx:layoutPr>{layout}<cx:subtotals><cx:idx val="0"/><cx:idx val="3"/></cx:subtotals></cx:layoutPr></cx:series></cx:plotAreaRegion><cx:axis id="0">{cat_axis}</cx:axis><cx:axis id="1"><cx:valScaling/><cx:majorGridlines/><cx:tickLabels/></cx:axis></cx:plotArea><cx:legend pos="t" align="ctr" overlay="0"/></cx:chart></cx:chartSpace>"#
    )
}

const STYLE: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cs:chartStyle xmlns:cs="http://schemas.microsoft.com/office/drawing/2012/chartStyle" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" id="395"><cs:axisTitle><cs:lnRef idx="0"/><cs:fillRef idx="0"/><cs:effectRef idx="0"/><cs:fontRef idx="minor"/><cs:defRPr sz="1330"/></cs:axisTitle><cs:categoryAxis><cs:lnRef idx="0"/><cs:fillRef idx="0"/><cs:effectRef idx="0"/><cs:fontRef idx="minor"/><cs:defRPr sz="1197"/></cs:categoryAxis><cs:dataLabel><cs:lnRef idx="0"/><cs:fillRef idx="0"/><cs:effectRef idx="0"/><cs:fontRef idx="minor"/><cs:defRPr sz="1197"/></cs:dataLabel><cs:legend><cs:lnRef idx="0"/><cs:fillRef idx="0"/><cs:effectRef idx="0"/><cs:fontRef idx="minor"/><cs:defRPr sz="1197"/></cs:legend><cs:title><cs:lnRef idx="0"/><cs:fillRef idx="0"/><cs:effectRef idx="0"/><cs:fontRef idx="minor"/><cs:defRPr sz="1862"/></cs:title><cs:valueAxis><cs:lnRef idx="0"/><cs:fillRef idx="0"/><cs:effectRef idx="0"/><cs:fontRef idx="minor"/><cs:defRPr sz="1197"/></cs:valueAxis></cs:chartStyle>"#;

const FRAME: &str = r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:cx1="http://schemas.microsoft.com/office/drawing/2015/9/8/chartex" Requires="cx1"><p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="90" name="Waterfall 1"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="914400" y="914400"/><a:ext cx="8128000" cy="5418667"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/drawing/2014/chartex"><cx:chart xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex" r:id="rIdCx"/></a:graphicData></a:graphic></p:graphicFrame></mc:Choice><mc:Fallback><p:sp><p:nvSpPr><p:cNvPr id="90" name="Waterfall 1"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/></p:sp></mc:Fallback></mc:AlternateContent>"#;

fn blank_deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let slide = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

/// A one-slide deck holding the chartEx part `cx`, with a style part when `style` is set.
fn deck(cx: &str, style: bool) -> Vec<u8> {
    let base = blank_deck();
    let mut z = zip::ZipArchive::new(Cursor::new(base)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for i in 0..z.len() {
        let mut f = z.by_index(i).expect("entry");
        let name = f.name().to_string();
        let mut data = vec![];
        f.read_to_end(&mut data).expect("read");
        if name == "ppt/slides/slide1.xml" {
            data = String::from_utf8(data).expect("utf8").replacen("</p:spTree>", &format!("{FRAME}</p:spTree>"), 1).into_bytes();
        } else if name == "ppt/slides/_rels/slide1.xml.rels" {
            data = String::from_utf8(data)
                .expect("utf8")
                .replace("</Relationships>", r#"<Relationship Id="rIdCx" Type="http://schemas.microsoft.com/office/2014/relationships/chartEx" Target="../charts/chartEx1.xml"/></Relationships>"#)
                .into_bytes();
        } else if name == "[Content_Types].xml" {
            data = String::from_utf8(data)
                .expect("utf8")
                .replace(
                    "</Types>",
                    r#"<Override PartName="/ppt/charts/chartEx1.xml" ContentType="application/vnd.ms-office.chartex+xml"/><Override PartName="/ppt/charts/style1.xml" ContentType="application/vnd.ms-office.chartstyle+xml"/></Types>"#,
                )
                .into_bytes();
        }
        out.start_file(name, opts).expect("start");
        out.write_all(&data).expect("write");
    }
    out.start_file("ppt/charts/chartEx1.xml", opts).expect("start");
    out.write_all(cx.as_bytes()).expect("write");
    if style {
        out.start_file("ppt/charts/_rels/chartEx1.xml.rels", opts).expect("start");
        out.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId2" Type="http://schemas.microsoft.com/office/2011/relationships/chartStyle" Target="style1.xml"/></Relationships>"#).expect("write");
        out.start_file("ppt/charts/style1.xml", opts).expect("start");
        out.write_all(STYLE.as_bytes()).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

fn chart(p: &Presentation) -> Chart {
    p.slides
        .iter()
        .flat_map(|s| s.shapes.iter())
        .find_map(|sh| match &sh.kind {
            ShapeKind::Chart(c) => Some((**c).clone()),
            _ => None,
        })
        .expect("a chart")
}

fn read(cx: &str, style: bool) -> Chart {
    let c = chart(&deckcraft_pptx::import(&deck(cx, style)).expect("import"));
    assert_eq!(c.kind, ChartType::Waterfall);
    c
}

#[test]
fn gap_width_is_read_as_a_fraction_of_a_bar() {
    let c = read(&waterfall_cx(true, "", r#"<cx:catScaling gapWidth="0.5"/><cx:tickLabels/>"#), false);
    assert!((c.gap_width - 0.5).abs() < 1e-9, "{}", c.gap_width);
}

#[test]
fn absent_gap_width_keeps_the_default() {
    let c = read(&waterfall_cx(true, "", "<cx:catScaling/><cx:tickLabels/>"), false);
    assert!((c.gap_width - Chart::default().gap_width).abs() < 1e-9, "{}", c.gap_width);
}

/// PowerPoint (Microsoft 365) draws connector lines on waterfalls whose `cx:layoutPr` has no
/// `cx:visibility` (two corpus decks, measured from its PDF export); only `connectorLines="0"`
/// turns them off.
#[test]
fn connector_lines_are_read_and_default_on() {
    let on = read(&waterfall_cx(true, r#"<cx:visibility connectorLines="1"/>"#, r#"<cx:catScaling gapWidth="0.5"/>"#), false);
    assert!(on.waterfall_connectors);
    let absent = read(&waterfall_cx(true, "", r#"<cx:catScaling gapWidth="0.5"/>"#), false);
    assert!(absent.waterfall_connectors, "no cx:visibility: PowerPoint draws connectors");
    let no_attr = read(&waterfall_cx(true, r#"<cx:visibility/>"#, r#"<cx:catScaling gapWidth="0.5"/>"#), false);
    assert!(no_attr.waterfall_connectors, "cx:visibility without connectorLines: connectors drawn");
    let off = read(&waterfall_cx(true, r#"<cx:visibility connectorLines="0"/>"#, r#"<cx:catScaling gapWidth="0.5"/>"#), false);
    assert!(!off.waterfall_connectors);
}

#[test]
fn connector_lines_and_gap_survive_save_and_reopen() {
    let doc =
        deckcraft_pptx::import(&deck(&waterfall_cx(true, r#"<cx:visibility connectorLines="1"/>"#, r#"<cx:catScaling gapWidth="0.5"/>"#), false))
            .expect("import");
    let again = chart(&deckcraft_pptx::import(&deckcraft_pptx::export(&doc).expect("export")).expect("reopen"));
    assert!(again.waterfall_connectors);
    assert!((again.gap_width - 0.5).abs() < 1e-9);

    // Edited, so the part is written from the model: the flag and gap are written too.
    let mut edited = doc.clone();
    for sl in &mut edited.slides {
        for sh in &mut Arc::make_mut(sl).shapes {
            if let ShapeKind::Chart(ch) = &mut sh.kind {
                ch.series[0].values[1] = Some(45.0);
            }
        }
    }
    let rebuilt = chart(&deckcraft_pptx::import(&deckcraft_pptx::export(&edited).expect("export")).expect("reopen"));
    assert_eq!(rebuilt.series[0].values[1], Some(45.0));
    assert!(rebuilt.waterfall_connectors);
    assert!((rebuilt.gap_width - 0.5).abs() < 1e-9);
    assert_eq!(rebuilt.subtotals, [0, 3]);

    let plain = deckcraft_pptx::import(&deck(&waterfall_cx(true, "", r#"<cx:catScaling gapWidth="0.5"/>"#), false)).expect("import");
    let mut plain_edit = plain.clone();
    for sl in &mut plain_edit.slides {
        for sh in &mut Arc::make_mut(sl).shapes {
            if let ShapeKind::Chart(ch) = &mut sh.kind {
                ch.series[0].values[1] = Some(45.0);
            }
        }
    }
    assert!(chart(&deckcraft_pptx::import(&deckcraft_pptx::export(&plain_edit).expect("export")).expect("reopen")).waterfall_connectors);

    // Turned off in the file: an edited save keeps them off.
    let off =
        deckcraft_pptx::import(&deck(&waterfall_cx(true, r#"<cx:visibility connectorLines="0"/>"#, r#"<cx:catScaling gapWidth="0.5"/>"#), false))
            .expect("import");
    assert!(!chart(&off).waterfall_connectors);
    let mut off_edit = off.clone();
    for sl in &mut off_edit.slides {
        for sh in &mut Arc::make_mut(sl).shapes {
            if let ShapeKind::Chart(ch) = &mut sh.kind {
                ch.series[0].values[1] = Some(45.0);
            }
        }
    }
    let reopened = chart(&deckcraft_pptx::import(&deckcraft_pptx::export(&off_edit).expect("export")).expect("reopen"));
    assert_eq!(reopened.series[0].values[1], Some(45.0));
    assert!(!reopened.waterfall_connectors, "connectorLines=\"0\" survives an edited save");
}

#[test]
fn style_part_sizes_are_the_defaults() {
    let c = read(&waterfall_cx(true, "", r#"<cx:catScaling gapWidth="0.5"/><cx:tickLabels/>"#), true);
    let s = c.style_text_sizes;
    assert_eq!(s.title, Some(18.62));
    assert_eq!((s.legend, s.data_label, s.category_axis, s.value_axis), (Some(11.97), Some(11.97), Some(11.97), Some(11.97)));
    assert_eq!(s.labels(), Some(11.97));
    // The chart part sets none of its own.
    assert_eq!((c.text_size, c.title_size), (None, None));
    // Unchanged, the part is written back as itself and still reads the style part's sizes.
    let again = chart(
        &deckcraft_pptx::import(
            &deckcraft_pptx::export(
                &deckcraft_pptx::import(&deck(&waterfall_cx(true, "", r#"<cx:catScaling gapWidth="0.5"/><cx:tickLabels/>"#), true)).expect("import"),
            )
            .expect("export"),
        )
        .expect("reopen"),
    );
    assert_eq!(again.style_text_sizes, s);
}

#[test]
fn explicit_text_sizes_beat_the_style_part() {
    let axis = r#"<cx:catScaling gapWidth="0.5"/><cx:tickLabels/><cx:txPr><a:bodyPr/><a:p><a:pPr><a:defRPr sz="1400"/></a:pPr><a:endParaRPr lang="en-US"/></a:p></cx:txPr>"#;
    let c = read(&waterfall_cx(true, "", axis), true);
    assert_eq!(c.text_size, Some(14.0));
    assert_eq!(c.style_text_sizes.value_axis, Some(11.97));
}

#[test]
fn no_category_data_labels_points_by_index() {
    let c = read(&waterfall_cx(false, "", r#"<cx:catScaling gapWidth="0.5"/><cx:tickLabels/>"#), false);
    assert!(c.categories.is_empty());
    assert!(c.index_categories);
    let hidden = read(&waterfall_cx(false, "", r#"<cx:catScaling gapWidth="0.5"/>"#), false);
    assert!(!hidden.index_categories);
    let named = read(&waterfall_cx(true, "", r#"<cx:catScaling gapWidth="0.5"/><cx:tickLabels/>"#), false);
    assert!(!named.index_categories);
}
