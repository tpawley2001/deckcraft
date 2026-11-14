//! A chart part that sets no text size anywhere draws its labels at PowerPoint's 10 pt default,
//! not at a size scaled to the chart frame. Any size in the part keeps the file's own sizes.

use super::{default_text_size, read_chart_xml};

const NS: &str =
    r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

fn tx(sz: u32) -> String {
    format!(r#"<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{sz}"/></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>"#)
}

fn ser(extra: &str) -> String {
    let pts: String = ["0.35", "0.29", "0.2"].iter().enumerate().map(|(k, v)| format!(r#"<c:pt idx="{k}"><c:v>{v}</c:v></c:pt>"#)).collect();
    let cats: String = ["A", "B", "C"].iter().enumerate().map(|(k, v)| format!(r#"<c:pt idx="{k}"><c:v>{v}</c:v></c:pt>"#)).collect();
    format!(
        r#"<c:ser><c:idx val="0"/><c:order val="0"/>{extra}<c:cat><c:strLit><c:ptCount val="3"/>{cats}</c:strLit></c:cat><c:val><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="3"/>{pts}</c:numLit></c:val></c:ser>"#
    )
}

/// A column chart: `title` goes before the plot area, `cat_tx` into the category axis, `dlbls`
/// into the series, `space_tx` after `c:chart`.
fn column(title: &str, cat_tx: &str, dlbls: &str, space_tx: &str) -> Vec<u8> {
    format!(
        r#"<c:chartSpace {NS}><c:chart>{title}<c:autoTitleDeleted val="{}"/><c:plotArea><c:layout/><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{}<c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/>{cat_tx}<c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:crossAx val="1"/></c:valAx></c:plotArea><c:legend><c:legendPos val="r"/></c:legend><c:plotVisOnly val="1"/></c:chart>{space_tx}</c:chartSpace>"#,
        if title.is_empty() { 1 } else { 0 },
        ser(dlbls),
    )
    .into_bytes()
}

#[test]
fn a_chart_without_any_size_takes_the_10_pt_default() {
    let c = read_chart_xml(&column("", "", "", "")).expect("chart reads");
    assert_eq!(c.text_size, Some(10.0));
    assert_eq!(c.chart_text_size, None, "no chart-space size is invented");
    assert_eq!(c.title_size, None, "the title keeps its own default");
    assert_eq!((c.cat_label_text.size, c.val_label_text.size), (None, None));
}

#[test]
fn a_chart_space_size_is_kept() {
    let c = read_chart_xml(&column("", "", "", &tx(1800))).expect("chart reads");
    assert_eq!(c.text_size, Some(18.0));
}

#[test]
fn an_axis_size_is_kept() {
    let c = read_chart_xml(&column("", &tx(1200), "", "")).expect("chart reads");
    assert_eq!(c.text_size, Some(12.0));
}

#[test]
fn a_data_label_size_leaves_the_text_size_unset() {
    let dlbls = format!(r#"<c:dLbls>{}<c:showVal val="1"/></c:dLbls>"#, tx(900));
    let c = read_chart_xml(&column("", "", &dlbls, "")).expect("chart reads");
    assert_eq!(c.text_size, None);
}

#[test]
fn a_title_run_size_leaves_the_text_size_unset() {
    let title = r#"<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:r><a:rPr lang="en-US" sz="2000"/><a:t>Sales</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>"#;
    let c = read_chart_xml(&column(title, "", "", "")).expect("chart reads");
    assert_eq!(c.title_size, Some(20.0));
    assert_eq!(c.text_size, None);
}

#[test]
fn a_style_part_label_size_wins_over_the_default() {
    let mut c = read_chart_xml(&column("", "", "", "")).expect("chart reads");
    c.text_size = None;
    c.style_text_sizes.value_axis = Some(9.0);
    default_text_size(&mut c, false);
    assert_eq!(c.text_size, None, "the renderer takes the style part's size");
}

#[test]
fn a_pie_chart_without_any_size_takes_the_10_pt_default() {
    let xml = format!(
        r#"<c:chartSpace {NS}><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:pieChart><c:varyColors val="1"/>{}<c:firstSliceAng val="0"/></c:pieChart></c:plotArea><c:legend><c:legendPos val="r"/></c:legend><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#,
        ser("")
    );
    let c = read_chart_xml(xml.as_bytes()).expect("chart reads");
    assert_eq!(c.text_size, Some(10.0));
    assert_eq!(c.chart_text_size, None);
}
