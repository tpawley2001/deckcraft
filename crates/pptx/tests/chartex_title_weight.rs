//! An Office 2016 chart's title (`cx:title`) with no bold set anywhere is drawn in regular weight,
//! as PowerPoint draws it (its PDF of a waterfall deck: "Chart Title" 18.62 pt regular): the chart
//! style part's `cs:title/cs:defRPr` has no `b`. The title's own `b` and the style part's `b` win.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Presentation, ShapeKind, defaults};

const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex""#;

/// A four-point waterfall whose `cx:title` is `title`.
fn waterfall_cx(title: &str) -> String {
    let (cat, layout, cat_axis) = (true, "", r#"<cx:catScaling gapWidth="0.5"/><cx:tickLabels/>"#);
    let cats = if cat {
        r#"<cx:strDim type="cat"><cx:f>Sheet1!$A$2:$A$5</cx:f><cx:lvl ptCount="4"><cx:pt idx="0">Start</cx:pt><cx:pt idx="1">Up</cx:pt><cx:pt idx="2">Down</cx:pt><cx:pt idx="3">End</cx:pt></cx:lvl></cx:strDim>"#
    } else {
        ""
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cx:chartSpace {NS}><cx:chartData><cx:data id="0">{cats}<cx:numDim type="val"><cx:f>Sheet1!$B$2:$B$5</cx:f><cx:lvl ptCount="4" formatCode="General"><cx:pt idx="0">100</cx:pt><cx:pt idx="1">30</cx:pt><cx:pt idx="2">-20</cx:pt><cx:pt idx="3">110</cx:pt></cx:lvl></cx:numDim></cx:data></cx:chartData><cx:chart>{title}<cx:plotArea><cx:plotAreaRegion><cx:series layoutId="waterfall" uniqueId="{{1}}"><cx:tx><cx:txData><cx:v>Amount</cx:v></cx:txData></cx:tx><cx:dataLabels pos="outEnd"><cx:visibility seriesName="0" categoryName="0" value="1"/></cx:dataLabels><cx:dataId val="0"/><cx:layoutPr>{layout}<cx:subtotals><cx:idx val="0"/><cx:idx val="3"/></cx:subtotals></cx:layoutPr></cx:series></cx:plotAreaRegion><cx:axis id="0">{cat_axis}</cx:axis><cx:axis id="1"><cx:valScaling/><cx:majorGridlines/><cx:tickLabels/></cx:axis></cx:plotArea><cx:legend pos="t" align="ctr" overlay="0"/></cx:chart></cx:chartSpace>"#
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
    deck_with(cx, style.then_some(STYLE))
}

/// [`deck`] with the style part `style` (none when `None`).
fn deck_with(cx: &str, style: Option<&str>) -> Vec<u8> {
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
    if let Some(style) = style {
        out.start_file("ppt/charts/_rels/chartEx1.xml.rels", opts).expect("start");
        out.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId2" Type="http://schemas.microsoft.com/office/2011/relationships/chartStyle" Target="style1.xml"/></Relationships>"#).expect("write");
        out.start_file("ppt/charts/style1.xml", opts).expect("start");
        out.write_all(style.as_bytes()).expect("write");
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

const AUTO_TITLE: &str = r#"<cx:title pos="t" align="ctr" overlay="0"/>"#;
const TEXT_TITLE: &str = r#"<cx:title pos="t" align="ctr" overlay="0"><cx:tx><cx:txData><cx:v>Flow</cx:v></cx:txData></cx:tx></cx:title>"#;
const BOLD_TITLE: &str = r#"<cx:title pos="t" align="ctr" overlay="0"><cx:tx><cx:txData><cx:v>Flow</cx:v></cx:txData></cx:tx><cx:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr b="1"/></a:pPr><a:endParaRPr lang="en-US"/></a:p></cx:txPr></cx:title>"#;

#[test]
fn automatic_title_with_the_style_part_is_regular() {
    let c = read(&waterfall_cx(AUTO_TITLE), true);
    assert_eq!(c.kind, ChartType::Waterfall);
    assert_eq!(c.title_bold, Some(false));
}

#[test]
fn text_title_with_the_style_part_is_regular() {
    assert_eq!(read(&waterfall_cx(TEXT_TITLE), true).title_bold, Some(false));
}

#[test]
fn title_without_a_style_part_is_regular() {
    assert_eq!(read(&waterfall_cx(TEXT_TITLE), false).title_bold, Some(false));
}

#[test]
fn the_titles_own_bold_wins() {
    assert_eq!(read(&waterfall_cx(BOLD_TITLE), true).title_bold, Some(true));
}

#[test]
fn a_bold_style_part_title_is_bold() {
    let p = deck_with(
        &waterfall_cx(TEXT_TITLE),
        Some(&STYLE.replace(r#"<cs:defRPr sz="1862"/></cs:title>"#, r#"<cs:defRPr sz="1862" b="1"/></cs:title>"#)),
    );
    assert_eq!(chart(&deckcraft_pptx::import(&p).expect("import")).title_bold, Some(true));
}
