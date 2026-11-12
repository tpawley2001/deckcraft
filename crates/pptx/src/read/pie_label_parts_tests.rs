//! Pie data labels show the parts `c:dLbls` asks for: series name, category name, value and
//! percentage, joined by `c:separator` (a line break on pies when the file gives none).
//! Expected text measured from PowerPoint's render of a pie with showCatName + showPercent.

use super::read_chart_xml;

/// A one-series pie with categories Approve / Disapprove / Neutral and values 0.37 / 0.59 / 0.04.
/// `group` goes inside `c:pieChart` (after the series), `series` inside `c:ser`.
fn pie(group: &str, series: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
<c:chart><c:plotArea><c:layout/><c:pieChart><c:varyColors val="1"/>
<c:ser><c:idx val="0"/><c:order val="0"/>
<c:tx><c:strRef><c:f>Sheet1!$B$1</c:f><c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>Poll</c:v></c:pt></c:strCache></c:strRef></c:tx>
{series}
<c:cat><c:strRef><c:f>Sheet1!$A$2:$A$4</c:f><c:strCache><c:ptCount val="3"/><c:pt idx="0"><c:v>Approve</c:v></c:pt><c:pt idx="1"><c:v>Disapprove</c:v></c:pt><c:pt idx="2"><c:v>Neutral</c:v></c:pt></c:strCache></c:strRef></c:cat>
<c:val><c:numRef><c:f>Sheet1!$B$2:$B$4</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="3"/><c:pt idx="0"><c:v>0.37000000000000016</c:v></c:pt><c:pt idx="1"><c:v>0.5900000000000003</c:v></c:pt><c:pt idx="2"><c:v>4.0000000000000029E-2</c:v></c:pt></c:numCache></c:numRef></c:val>
</c:ser>{group}<c:firstSliceAng val="0"/></c:pieChart></c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#
    )
}

fn labels(xml: &str) -> Vec<Option<String>> {
    let c = read_chart_xml(xml.as_bytes()).expect("chart parses");
    (0..3).map(|i| c.pie_label_text(0, i)).collect()
}

fn some(v: &[&str]) -> Vec<Option<String>> {
    v.iter().map(|s| Some((*s).to_string())).collect()
}

#[test]
fn category_and_percent_on_two_lines() {
    // PowerPoint: "Approve" over "37%", "Disapprove" over "59%", "Neutral" over "4%".
    let g = r#"<c:dLbls><c:numFmt formatCode="0%" sourceLinked="0"/><c:showCatName val="1"/><c:showPercent val="1"/><c:showLeaderLines val="1"/></c:dLbls>"#;
    assert_eq!(labels(&pie(g, "")), some(&["Approve\n37%", "Disapprove\n59%", "Neutral\n4%"]));
}

#[test]
fn percent_alone_uses_whole_percent_by_default() {
    // No label number format: the percentage is drawn as "0%".
    let g = r#"<c:dLbls><c:showVal val="0"/><c:showPercent val="1"/></c:dLbls>"#;
    assert_eq!(labels(&pie(g, "")), some(&["37%", "59%", "4%"]));
}

#[test]
fn explicit_separator_and_part_order() {
    // Series name, category name, value, percentage, joined by the file's separator.
    let g = r#"<c:dLbls><c:showVal val="1"/><c:showCatName val="1"/><c:showSerName val="1"/><c:showPercent val="1"/><c:separator>; </c:separator></c:dLbls>"#;
    assert_eq!(labels(&pie(g, "")), some(&["Poll; Approve; 0.37; 37%", "Poll; Disapprove; 0.59; 59%", "Poll; Neutral; 0.04; 4%"]));
}

#[test]
fn bare_flags_mean_true() {
    let g = r#"<c:dLbls><c:showCatName/><c:showPercent/></c:dLbls>"#;
    assert_eq!(labels(&pie(g, "")), some(&["Approve\n37%", "Disapprove\n59%", "Neutral\n4%"]));
}

#[test]
fn series_labels_replace_the_groups() {
    // The group asks for category + percent; the series' own dLbls asks for the category only.
    let g = r#"<c:dLbls><c:showCatName val="1"/><c:showPercent val="1"/></c:dLbls>"#;
    let s = r#"<c:dLbls><c:showVal val="0"/><c:showCatName val="1"/><c:showPercent val="0"/></c:dLbls>"#;
    assert_eq!(labels(&pie(g, s)), some(&["Approve", "Disapprove", "Neutral"]));
}

#[test]
fn no_parts_no_label() {
    let g = r#"<c:dLbls><c:showVal val="0"/><c:showCatName val="0"/><c:showPercent val="0"/></c:dLbls>"#;
    assert_eq!(labels(&pie(g, "")), vec![None, None, None]);
    // Out of range point.
    let c = read_chart_xml(pie(g, "").as_bytes()).expect("chart parses");
    assert_eq!(c.pie_label_text(0, 7), None);
    assert_eq!(c.pie_label_text(3, 0), None);
}
