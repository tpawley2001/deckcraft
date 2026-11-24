//! A deleted axis (`c:delete`, ECMA-376 Part 1 §21.2.2.40) stays hidden: the horizontal value axis of a
//! scatter or bubble chart on read, and hidden value axes through a save and reopen.

use super::read_chart_xml;
use crate::write::chart::chart_xml;

const NS: &str =
    r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

fn num(vals: &[&str]) -> String {
    let pts: String = vals.iter().enumerate().map(|(k, v)| format!(r#"<c:pt idx="{k}"><c:v>{v}</c:v></c:pt>"#)).collect();
    format!(r#"<c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="{}"/>{pts}</c:numLit>"#, vals.len())
}

fn val_ax(id: u32, cross: u32, pos: &str, delete: u8, extra: &str) -> String {
    format!(
        r#"<c:valAx><c:axId val="{id}"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="{delete}"/><c:axPos val="{pos}"/>{extra}<c:crossAx val="{cross}"/></c:valAx>"#
    )
}

/// A scatter chart; `x_del` / `y_del` are the `c:delete` values of the X (bottom) and Y (left) value axes.
fn scatter(x_del: u8, y_del: u8, x_extra: &str) -> Vec<u8> {
    format!(
        r#"<c:chartSpace {NS}><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:scatterChart><c:scatterStyle val="smoothMarker"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:xVal>{}</c:xVal><c:yVal>{}</c:yVal><c:smooth val="1"/></c:ser><c:axId val="1"/><c:axId val="2"/></c:scatterChart>{}{}</c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#,
        num(&["1", "2", "3", "4"]),
        num(&["4.3", "2.5", "3.5", "4.5"]),
        val_ax(1, 2, "b", x_del, x_extra),
        val_ax(2, 1, "l", y_del, ""),
    )
    .into_bytes()
}

fn bubble(x_del: u8) -> Vec<u8> {
    format!(
        r#"<c:chartSpace {NS}><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:bubbleChart><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:xVal>{}</c:xVal><c:yVal>{}</c:yVal><c:bubbleSize>{}</c:bubbleSize><c:bubble3D val="0"/></c:ser><c:axId val="1"/><c:axId val="2"/></c:bubbleChart>{}{}</c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#,
        num(&["1", "2", "3"]),
        num(&["2", "4", "3"]),
        num(&["5", "8", "3"]),
        val_ax(1, 2, "b", x_del, ""),
        val_ax(2, 1, "l", 0, ""),
    )
    .into_bytes()
}

#[test]
fn scatter_deleted_x_value_axis_is_hidden() {
    let c = read_chart_xml(&scatter(1, 0, "")).expect("chart reads");
    assert!(c.x_hidden, "X valAx with c:delete=1 must hide the X axis");
    assert!(!c.y_hidden);
}

#[test]
fn scatter_visible_axes_stay_visible() {
    let c = read_chart_xml(&scatter(0, 0, "")).expect("chart reads");
    assert!(!c.x_hidden);
    assert!(!c.y_hidden);
}

#[test]
fn scatter_x_tick_labels_none_is_hidden() {
    let c = read_chart_xml(&scatter(0, 0, r#"<c:tickLblPos val="none"/>"#)).expect("chart reads");
    assert!(c.x_hidden, "tickLblPos=none on the X valAx hides its labels like on the other axes");
}

#[test]
fn bubble_deleted_x_value_axis_is_hidden() {
    let c = read_chart_xml(&bubble(1)).expect("chart reads");
    assert!(c.x_hidden);
    assert!(!c.y_hidden);
}

#[test]
fn hidden_scatter_x_axis_survives_save() {
    let c = read_chart_xml(&scatter(1, 0, "")).expect("chart reads");
    let back = read_chart_xml(&chart_xml(&c).0).expect("written chart reads");
    assert!(back.x_hidden, "a hidden scatter X axis must still be hidden after save + reopen");
    assert!(!back.y_hidden);
}

#[test]
fn hidden_value_axis_survives_save() {
    let c = read_chart_xml(&scatter(0, 1, "")).expect("chart reads");
    assert!(c.y_hidden);
    let back = read_chart_xml(&chart_xml(&c).0).expect("written chart reads");
    assert!(back.y_hidden, "a hidden value axis must still be hidden after save + reopen");
    assert!(!back.x_hidden);
}
