//! Chart flags written in the short form, with no `val` attribute (`<c:delete/>`), take the schema
//! default of `CT_Boolean`, which is true (ECMA-376 Part 1 §21.2.2: the `val` attribute of a
//! `CT_Boolean` defaults to `true`). python-pptx writes `<c:delete/>` for a hidden axis
//! (storytold/deckcraft#2564). An explicit `val="0"` stays false, and a missing element keeps its
//! existing meaning.

use super::read_chart_xml;
use deckcraft_model::chart::{Chart, ChartType};

const NS: &str =
    r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

/// A one-series line chart. `space` goes first in `c:chartSpace`, `chart` first in `c:chart`
/// (after the title), `group` after `c:grouping`, `ser` after the series values, `cat_ax` /
/// `val_ax` after each axis' `c:axPos`, and `legend` after `c:legendPos`.
struct Parts<'a> {
    space: &'a str,
    title: &'a str,
    chart: &'a str,
    group: &'a str,
    ser: &'a str,
    cat_ax: &'a str,
    val_ax: &'a str,
    legend: &'a str,
}

const BASE: Parts<'static> = Parts { space: "", title: "", chart: "", group: "", ser: "", cat_ax: "", val_ax: "", legend: "" };

fn read(p: Parts<'_>) -> Chart {
    let pts = |vals: &[&str]| vals.iter().enumerate().map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#)).collect::<String>();
    let xml = format!(
        r#"<c:chartSpace {NS}>{space}<c:chart>{title}{chart}<c:plotArea><c:layout/><c:lineChart><c:grouping val="standard"/>{group}<c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:v>S</c:v></c:tx><c:cat><c:strLit><c:ptCount val="3"/>{cat}</c:strLit></c:cat><c:val><c:numLit><c:ptCount val="3"/>{val}</c:numLit></c:val>{ser}</c:ser><c:axId val="1"/><c:axId val="2"/></c:lineChart><c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:axPos val="b"/>{cat_ax}<c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:axPos val="l"/>{val_ax}<c:crossAx val="1"/></c:valAx></c:plotArea><c:legend><c:legendPos val="r"/>{legend}</c:legend><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#,
        space = p.space,
        title = p.title,
        chart = p.chart,
        group = p.group,
        ser = p.ser,
        cat_ax = p.cat_ax,
        val_ax = p.val_ax,
        legend = p.legend,
        cat = pts(&["A", "B", "C"]),
        val = pts(&["30", "50", "40"]),
    );
    read_chart_xml(xml.as_bytes()).expect("chart reads")
}

#[test]
fn short_form_delete_hides_the_value_axis() {
    // storytold/deckcraft#2564: python-pptx's `value_axis.visible = False`.
    assert!(read(Parts { val_ax: "<c:delete/>", ..BASE }).y_hidden);
    assert!(read(Parts { val_ax: r#"<c:delete val="1"/>"#, ..BASE }).y_hidden);
    assert!(!read(Parts { val_ax: r#"<c:delete val="0"/>"#, ..BASE }).y_hidden);
    assert!(!read(BASE).y_hidden);
}

#[test]
fn short_form_delete_hides_the_category_axis() {
    assert!(read(Parts { cat_ax: "<c:delete/>", ..BASE }).x_hidden);
    assert!(!read(Parts { cat_ax: r#"<c:delete val="0"/>"#, ..BASE }).x_hidden);
}

#[test]
fn short_form_auto_title_deleted_drops_the_title() {
    let title = r#"<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:r><a:t>Sales</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>"#;
    assert_eq!(read(Parts { title, chart: "<c:autoTitleDeleted/>", ..BASE }).title, None);
    assert_eq!(read(Parts { title, chart: r#"<c:autoTitleDeleted val="0"/>"#, ..BASE }).title.as_deref(), Some("Sales"));
}

#[test]
fn short_form_date1904_sets_the_1904_date_system() {
    assert!(read(Parts { space: "<c:date1904/>", ..BASE }).date1904);
    assert!(!read(Parts { space: r#"<c:date1904 val="0"/>"#, ..BASE }).date1904);
}

#[test]
fn short_form_no_multi_level_labels_is_set() {
    assert!(read(Parts { cat_ax: "<c:noMultiLvlLbl/>", ..BASE }).no_multi_level_labels);
    assert!(!read(Parts { cat_ax: r#"<c:noMultiLvlLbl val="0"/>"#, ..BASE }).no_multi_level_labels);
}

#[test]
fn short_form_legend_overlay_draws_over_the_plot() {
    assert!(read(Parts { legend: "<c:overlay/>", ..BASE }).legend_overlay);
    assert!(!read(Parts { legend: r#"<c:overlay val="0"/>"#, ..BASE }).legend_overlay);
}

#[test]
fn short_form_marker_makes_a_line_with_markers() {
    assert_eq!(read(Parts { group: "<c:marker/>", ..BASE }).kind, ChartType::LineMarkers);
    assert_eq!(read(Parts { group: r#"<c:marker val="0"/>"#, ..BASE }).kind, ChartType::Line);
}

#[test]
fn short_form_smooth_smooths_the_series() {
    let c = read(Parts { ser: "<c:smooth/>", ..BASE });
    assert!(c.series[0].smooth);
    let c = read(Parts { ser: r#"<c:smooth val="0"/>"#, ..BASE });
    assert!(!c.series[0].smooth);
}

#[test]
fn short_form_trendline_equation_and_r_squared_are_shown() {
    let ser = r#"<c:trendline><c:trendlineType val="linear"/><c:dispRSqr/><c:dispEq/></c:trendline>"#;
    let c = read(Parts { ser, ..BASE });
    let t = &c.series[0].trendlines[0];
    assert!(t.disp_eq && t.disp_r_sqr, "{t:?}");
    let ser = r#"<c:trendline><c:trendlineType val="linear"/><c:dispRSqr val="0"/><c:dispEq val="0"/></c:trendline>"#;
    let c = read(Parts { ser, ..BASE });
    let t = &c.series[0].trendlines[0];
    assert!(!t.disp_eq && !t.disp_r_sqr, "{t:?}");
}

#[test]
fn short_form_no_end_cap_drops_the_error_bar_caps() {
    let ser = r#"<c:errBars><c:errDir val="y"/><c:errBarType val="both"/><c:errValType val="fixedVal"/><c:noEndCap/><c:val val="5"/></c:errBars>"#;
    let e = read(Parts { ser, ..BASE }).series[0].error_bars.clone().expect("error bars");
    assert!(!e.end_cap, "{e:?}");
    let ser =
        r#"<c:errBars><c:errDir val="y"/><c:errBarType val="both"/><c:errValType val="fixedVal"/><c:noEndCap val="0"/><c:val val="5"/></c:errBars>"#;
    let e = read(Parts { ser, ..BASE }).series[0].error_bars.clone().expect("error bars");
    assert!(e.end_cap, "{e:?}");
}
