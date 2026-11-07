//! An Office 2016 chart's title weight survives a save and a reopen: unchanged, the part is kept
//! as read; rebuilt from the model, the title's own `b` is written when it is bold, and a weight
//! that came from the style part (`cs:title/cs:defRPr@b`) stays there.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{LayoutType, Presentation, ShapeKind, defaults};

const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex""#;

/// A four-point waterfall whose `cx:title` is `title`.
fn waterfall_cx(title: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cx:chartSpace {NS}><cx:chartData><cx:data id="0"><cx:strDim type="cat"><cx:f>Sheet1!$A$2:$A$5</cx:f><cx:lvl ptCount="4"><cx:pt idx="0">Start</cx:pt><cx:pt idx="1">Up</cx:pt><cx:pt idx="2">Down</cx:pt><cx:pt idx="3">End</cx:pt></cx:lvl></cx:strDim><cx:numDim type="val"><cx:f>Sheet1!$B$2:$B$5</cx:f><cx:lvl ptCount="4" formatCode="General"><cx:pt idx="0">100</cx:pt><cx:pt idx="1">30</cx:pt><cx:pt idx="2">-20</cx:pt><cx:pt idx="3">110</cx:pt></cx:lvl></cx:numDim></cx:data></cx:chartData><cx:chart>{title}<cx:plotArea><cx:plotAreaRegion><cx:series layoutId="waterfall" uniqueId="{{1}}"><cx:tx><cx:txData><cx:v>Amount</cx:v></cx:txData></cx:tx><cx:dataLabels pos="outEnd"><cx:visibility seriesName="0" categoryName="0" value="1"/></cx:dataLabels><cx:dataId val="0"/><cx:layoutPr><cx:catScaling gapWidth="0.5"/><cx:tickLabels/><cx:subtotals><cx:idx val="0"/><cx:idx val="3"/></cx:subtotals></cx:layoutPr></cx:series></cx:plotAreaRegion><cx:axis id="0"><cx:catScaling gapWidth="0.5"/><cx:tickLabels/></cx:axis><cx:axis id="1"><cx:valScaling/><cx:majorGridlines/><cx:tickLabels/></cx:axis></cx:plotArea><cx:legend pos="t" align="ctr" overlay="0"/></cx:chart></cx:chartSpace>"#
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

/// A one-slide deck holding the chartEx part `cx`, with the style part `style` when set.
fn deck(cx: &str, style: Option<&str>) -> Vec<u8> {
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

fn read(cx: &str, style: Option<&str>) -> Presentation {
    deckcraft_pptx::import(&deck(cx, style)).expect("import")
}

/// `p` saved and reopened.
fn reopen(p: &Presentation) -> Presentation {
    deckcraft_pptx::import(&deckcraft_pptx::export(p).expect("export")).expect("reopen")
}

/// `p` with the waterfall's second value edited, so its part is rebuilt from the model.
fn edited(p: &Presentation) -> Presentation {
    let mut p = p.clone();
    for sl in &mut p.slides {
        for sh in &mut Arc::make_mut(sl).shapes {
            if let ShapeKind::Chart(ch) = &mut sh.kind
                && let Some(v) = ch.series.first_mut().and_then(|s| s.values.get_mut(1))
            {
                *v = Some(45.0);
            }
        }
    }
    p
}

const TEXT_TITLE: &str = r#"<cx:title pos="t" align="ctr" overlay="0"><cx:tx><cx:txData><cx:v>Flow</cx:v></cx:txData></cx:tx></cx:title>"#;
const BOLD_TITLE: &str = r#"<cx:title pos="t" align="ctr" overlay="0"><cx:tx><cx:txData><cx:v>Flow</cx:v></cx:txData></cx:tx><cx:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr b="1"/></a:pPr><a:endParaRPr lang="en-US"/></a:p></cx:txPr></cx:title>"#;

#[test]
fn a_regular_title_stays_regular_through_save_and_edit() {
    let doc = read(&waterfall_cx(TEXT_TITLE), Some(STYLE));
    assert_eq!(chart(&doc).title_bold, Some(false));
    assert_eq!(chart(&reopen(&doc)).title_bold, Some(false));
    let rebuilt = reopen(&edited(&doc));
    assert_eq!(chart(&rebuilt).title_bold, Some(false));
    assert_eq!(chart(&rebuilt).series[0].values[1], Some(45.0));
}

#[test]
fn a_bold_title_stays_bold_through_save_and_edit() {
    let doc = read(&waterfall_cx(BOLD_TITLE), Some(STYLE));
    assert_eq!(chart(&doc).title_bold, Some(true));
    assert_eq!(chart(&reopen(&doc)).title_bold, Some(true));
    assert_eq!(chart(&reopen(&edited(&doc))).title_bold, Some(true));
}

#[test]
fn a_bold_style_part_title_stays_bold_through_save_and_edit() {
    let style = STYLE.replace(r#"<cs:defRPr sz="1862"/></cs:title>"#, r#"<cs:defRPr sz="1862" b="1"/></cs:title>"#);
    let doc = read(&waterfall_cx(TEXT_TITLE), Some(&style));
    assert_eq!(chart(&doc).title_bold, Some(true));
    assert_eq!(chart(&reopen(&doc)).title_bold, Some(true));
    assert_eq!(chart(&reopen(&edited(&doc))).title_bold, Some(true));
}

#[test]
fn a_title_without_a_style_part_stays_regular_through_save_and_edit() {
    let doc = read(&waterfall_cx(TEXT_TITLE), None);
    assert_eq!(chart(&doc).title_bold, Some(false));
    assert_eq!(chart(&reopen(&doc)).title_bold, Some(false));
    assert_eq!(chart(&reopen(&edited(&doc))).title_bold, Some(false));
}

#[test]
fn a_classic_chart_title_is_still_bold_by_default() {
    let mut c = Chart::sample(ChartType::Column);
    c.title_bold = None;
    let mut p = defaults::new_presentation(None);
    let slide = Arc::make_mut(p.slides.first_mut().expect("slide"));
    slide.shapes.clear();
    slide.shapes.push(deckcraft_model::Shape { kind: ShapeKind::Chart(Box::new(c)), ..Default::default() });
    assert_eq!(chart(&reopen(&p)).title_bold, None);
}

const THEME_OVERRIDE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/themeOverride";
const THEME_OVERRIDE_CT: &str = "application/vnd.openxmlformats-officedocument.themeOverride+xml";
const THEME_OVERRIDE: &str = r#"<a:themeOverride xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:clrScheme name="Source"><a:dk1><a:srgbClr val="000000"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1><a:accent1><a:srgbClr val="00B050"/></a:accent1></a:clrScheme></a:themeOverride>"#;

/// `deck` with a theme override part related from the chartEx part.
fn with_theme_override(bytes: Vec<u8>) -> Vec<u8> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for i in 0..z.len() {
        let mut f = z.by_index(i).expect("entry");
        let name = f.name().to_string();
        let mut data = vec![];
        f.read_to_end(&mut data).expect("read");
        if name == "ppt/charts/_rels/chartEx1.xml.rels" {
            data = String::from_utf8(data)
                .expect("utf8")
                .replace(
                    "</Relationships>",
                    &format!(r#"<Relationship Id="rIdTo1" Type="{THEME_OVERRIDE_REL}" Target="../theme/themeOverride1.xml"/></Relationships>"#),
                )
                .into_bytes();
        } else if name == "[Content_Types].xml" {
            data = String::from_utf8(data)
                .expect("utf8")
                .replace("</Types>", &format!(r#"<Override PartName="/ppt/theme/themeOverride1.xml" ContentType="{THEME_OVERRIDE_CT}"/></Types>"#))
                .into_bytes();
        }
        out.start_file(name, opts).expect("start");
        out.write_all(&data).expect("write");
    }
    out.start_file("ppt/theme/themeOverride1.xml", opts).expect("start");
    out.write_all(THEME_OVERRIDE.as_bytes()).expect("write");
    out.finish().expect("finish").into_inner()
}

/// The parts of `bytes` as (name, data).
fn entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    (0..z.len())
        .map(|i| {
            let mut e = z.by_index(i).expect("entry");
            let mut d = vec![];
            e.read_to_end(&mut d).expect("read");
            (e.name().to_string(), d)
        })
        .collect()
}

#[test]
fn a_rebuilt_chart_keeps_its_theme_override_and_its_title_weight() {
    let doc = deckcraft_pptx::import(&with_theme_override(deck(&waterfall_cx(TEXT_TITLE), Some(STYLE)))).expect("import");
    let c = chart(&doc);
    assert_eq!(c.title_bold, Some(false));
    assert!(c.theme_override.is_some(), "the theme override is read");
    let out = deckcraft_pptx::export(&edited(&doc)).expect("export");
    let list = entries(&out);
    let text = |n: &str| list.iter().find(|(m, _)| m == n).map(|(_, d)| String::from_utf8_lossy(d).into_owned());
    // The rebuilt chart part relates both its style part and its theme override, and both exist.
    let mut found = false;
    for (n, d) in list.iter().filter(|(n, _)| n.starts_with("ppt/charts/_rels/") && n.ends_with(".rels")) {
        let s = String::from_utf8_lossy(d);
        if !s.contains("/chartStyle") {
            continue;
        }
        let target = |ty: &str| {
            s.split("<Relationship ").find(|r| r.contains(ty)).and_then(|r| r.split("Target=\"").nth(1)).and_then(|t| t.split('"').next()).map(|t| {
                match t.strip_prefix("../") {
                    Some(rest) => format!("ppt/{rest}"),
                    None => format!("ppt/charts/{t}"),
                }
            })
        };
        let style = target("/chartStyle").expect("a style relationship");
        let theme = target(THEME_OVERRIDE_REL).expect("the theme override relationship");
        assert!(text(&style).is_some_and(|x| x.contains(r#"<cs:defRPr sz="1862" b="0"/>"#)), "style part {style}: {:?}", text(&style));
        assert!(text(&theme).is_some_and(|x| x.contains("00B050")), "theme override {theme} missing");
        assert!(text("[Content_Types].xml").is_some_and(|x| x.contains(&format!("/{theme}"))), "content type for {theme}");
        assert!(n.starts_with("ppt/charts/_rels/"), "{n}");
        found = true;
    }
    assert!(found, "no rebuilt chart keeps its style part");
    let back = deckcraft_pptx::import(&out).expect("reopen");
    let c = chart(&back);
    assert_eq!(c.title_bold, Some(false));
    assert!(c.theme_override.is_some(), "the theme override survives");
    assert_eq!(c.series[0].values[1], Some(45.0));
}

#[test]
fn a_title_that_sets_regular_wins_over_a_bold_style_part() {
    let style = STYLE.replace(r#"<cs:defRPr sz="1862"/></cs:title>"#, r#"<cs:defRPr sz="1862" b="1"/></cs:title>"#);
    let regular = TEXT_TITLE.replace("</cx:tx>", r#"</cx:tx><cx:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr b="0"/></a:pPr></a:p></cx:txPr>"#);
    let doc = read(&waterfall_cx(&regular), Some(&style));
    assert_eq!(chart(&doc).title_bold, Some(false));
    assert_eq!(chart(&reopen(&doc)).title_bold, Some(false));
    assert_eq!(chart(&reopen(&edited(&doc))).title_bold, Some(false));
}
