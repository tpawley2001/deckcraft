//! A series' data label position (`c:dLbls/c:dLblPos`, ECMA-376 Part 1 §21.2.2.48) and its
//! per-point overrides (`c:dLbl`, §21.2.2.47: an index plus its own position, or `c:delete`).

use deckcraft_model::chart::{LabelPos, PointLabel};

use super::read_chart_xml;

const NS: &str =
    r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

fn scatter(dlbls: &str) -> Vec<u8> {
    let num = |vals: &[&str]| -> String {
        let pts: String = vals.iter().enumerate().map(|(k, v)| format!(r#"<c:pt idx="{k}"><c:v>{v}</c:v></c:pt>"#)).collect();
        format!(r#"<c:numLit><c:formatCode>General</c:formatCode><c:ptCount val="{}"/>{pts}</c:numLit>"#, vals.len())
    };
    format!(
        r#"<c:chartSpace {NS}><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/>{dlbls}<c:xVal>{}</c:xVal><c:yVal>{}</c:yVal><c:smooth val="0"/></c:ser><c:axId val="1"/><c:axId val="2"/></c:scatterChart><c:valAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:crossAx val="2"/></c:valAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:crossAx val="1"/></c:valAx></c:plotArea><c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#,
        num(&["0.7", "1.8", "2.6"]),
        num(&["2.7", "3.2", "0.8"]),
    )
    .into_bytes()
}

const SHOW: &str = r#"<c:showLegendKey val="0"/><c:showVal val="1"/><c:showCatName val="0"/><c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/>"#;

#[test]
fn no_position_reads_as_none() {
    let c = read_chart_xml(&scatter(&format!("<c:dLbls>{SHOW}</c:dLbls>"))).expect("chart reads");
    let s = &c.series[0];
    assert_eq!(s.data_labels, Some(true));
    assert_eq!(s.label_pos, None);
    assert!(s.point_labels.is_empty());
}

#[test]
fn series_positions_read() {
    for (val, want) in [
        ("r", LabelPos::Right),
        ("l", LabelPos::Left),
        ("t", LabelPos::Top),
        ("b", LabelPos::Bottom),
        ("ctr", LabelPos::Center),
        ("outEnd", LabelPos::OutEnd),
        ("inEnd", LabelPos::InEnd),
        ("inBase", LabelPos::InBase),
        ("bestFit", LabelPos::BestFit),
    ] {
        let c = read_chart_xml(&scatter(&format!(r#"<c:dLbls><c:dLblPos val="{val}"/>{SHOW}</c:dLbls>"#))).expect("chart reads");
        assert_eq!(c.series[0].label_pos, Some(want), "dLblPos {val}");
    }
}

#[test]
fn an_unknown_position_reads_as_none() {
    let c = read_chart_xml(&scatter(&format!(r#"<c:dLbls><c:dLblPos val="sideways"/>{SHOW}</c:dLbls>"#))).expect("chart reads");
    assert_eq!(c.series[0].label_pos, None);
}

#[test]
fn point_overrides_read_by_index() {
    let dlbls = format!(
        r#"<c:dLbls><c:dLbl><c:idx val="1"/><c:layout/><c:dLblPos val="ctr"/>{SHOW}</c:dLbl><c:dLbl><c:idx val="2"/><c:delete val="1"/></c:dLbl><c:dLblPos val="r"/>{SHOW}</c:dLbls>"#
    );
    let c = read_chart_xml(&scatter(&dlbls)).expect("chart reads");
    let s = &c.series[0];
    assert_eq!(s.label_pos, Some(LabelPos::Right));
    let mut got = s.point_labels.clone();
    got.sort_by_key(|(i, _)| *i);
    assert_eq!(
        got,
        vec![
            (1, PointLabel { pos: Some(LabelPos::Center), deleted: false, ..Default::default() }),
            (2, PointLabel { pos: None, deleted: true, ..Default::default() })
        ]
    );
}
