//! An axis without a text size of its own takes the whole chart's (`c:chartSpace/c:txPr`), not
//! another axis's: PowerPoint draws such a value axis at the chart's size.

use super::read_chart_xml;

/// A clustered column chart; `val_sz`/`cat_sz`/`chart_sz` are the `defRPr sz` of the value axis,
/// category axis and chart space `c:txPr` (in hundredths of a point), `None` = no `c:txPr`.
fn chart(val_sz: Option<u32>, cat_sz: Option<u32>, chart_sz: Option<u32>) -> Vec<u8> {
    let tx = |sz: Option<u32>| {
        sz.map_or(String::new(), |s| {
            format!(r#"<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="{s}"/></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr>"#)
        })
    };
    let ser = |i: u32, name: &str, vals: [&str; 4]| {
        let pts: String = vals.iter().enumerate().map(|(k, v)| format!(r#"<c:pt idx="{k}"><c:v>{v}</c:v></c:pt>"#)).collect();
        let cats: String = (1..=4).map(|k| format!(r#"<c:pt idx="{}"><c:v>Category {k}</c:v></c:pt>"#, k - 1)).collect();
        format!(
            r#"<c:ser><c:idx val="{i}"/><c:order val="{i}"/><c:tx><c:strRef><c:f>Sheet1!$B$1</c:f><c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>{name}</c:v></c:pt></c:strCache></c:strRef></c:tx><c:cat><c:strRef><c:f>Sheet1!$A$2:$A$5</c:f><c:strCache><c:ptCount val="4"/>{cats}</c:strCache></c:strRef></c:cat><c:val><c:numRef><c:f>Sheet1!$B$2:$B$5</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="4"/>{pts}</c:numCache></c:numRef></c:val></c:ser>"#
        )
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:chart><c:autoTitleDeleted val="0"/><c:plotArea><c:layout/><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/>{}{}{}<c:gapWidth val="150"/><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>{}<c:crossAx val="2"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:majorGridlines/><c:numFmt formatCode="General" sourceLinked="1"/><c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/>{}<c:crossAx val="1"/><c:crosses val="autoZero"/><c:crossBetween val="between"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/></c:chart>{}</c:chartSpace>"#,
        ser(0, "Series 1", ["4.3", "2.5", "3.5", "4.5"]),
        ser(1, "Series 2", ["2.4", "4.4", "1.8", "2.8"]),
        ser(2, "Series 3", ["2.0", "2.0", "3.0", "5.0"]),
        tx(cat_sz),
        tx(val_sz),
        tx(chart_sz),
    )
    .into_bytes()
}

/// (value-axis label size, category-axis label size) as read.
fn sizes(val_sz: Option<u32>, cat_sz: Option<u32>, chart_sz: Option<u32>) -> (Option<f64>, Option<f64>) {
    let c = read_chart_xml(&chart(val_sz, cat_sz, chart_sz)).expect("chart reads");
    (c.val_label_text.size, c.cat_label_text.size)
}

#[test]
fn value_axis_without_its_own_size_takes_the_chart_space_size() {
    // PowerPoint draws this value axis at 18 pt (labels "0" and "10"), not the category axis's 10 pt.
    assert_eq!(sizes(None, Some(1000), Some(1800)), (Some(18.0), Some(10.0)));
}

#[test]
fn category_axis_without_its_own_size_takes_the_chart_space_size() {
    assert_eq!(sizes(Some(1200), None, Some(1400)), (Some(12.0), Some(14.0)));
}

#[test]
fn an_axis_own_size_wins_over_the_chart_space_size() {
    assert_eq!(sizes(Some(900), Some(1100), Some(1800)), (Some(9.0), Some(11.0)));
}

#[test]
fn no_sizes_anywhere_stay_unset() {
    assert_eq!(sizes(None, None, None), (None, None));
    assert_eq!(sizes(None, Some(1000), None), (None, Some(10.0)));
}
