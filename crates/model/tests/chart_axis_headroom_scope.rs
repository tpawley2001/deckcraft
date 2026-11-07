//! Scope of the 3-D column/bar automatic value-axis rule.
use deckcraft_model::chart::{Chart, ChartType, Series, View3d};

fn chart(kind: ChartType) -> Chart {
    Chart {
        kind,
        view3d: Some(View3d::default()),
        series: vec![Series { values: vec![Some(2.0), Some(5.0)], ..Default::default() }],
        ..Default::default()
    }
}

#[test]
fn stacked_columns_and_bars_omit_headroom() {
    for kind in [ChartType::StackedColumn, ChartType::StackedBar] {
        let mut c = chart(kind);
        c.series.push(Series { values: vec![Some(1.0), Some(5.0)], ..Default::default() });
        assert_eq!(c.axis_scale(false, 10), Some((0.0, 10.0, 2.0)));
        c.view3d = None;
        assert_eq!(c.axis_scale(false, 10), Some((0.0, 12.0, 2.0)));
    }
}

#[test]
fn other_three_d_types_keep_their_scales() {
    for kind in [ChartType::Line, ChartType::Area, ChartType::Pie] {
        assert_eq!(chart(kind).axis_scale(false, 6), Some((0.0, 6.0, 1.0)));
    }
    for kind in [ChartType::PercentColumn, ChartType::PercentBar] {
        assert_eq!(chart(kind).axis_scale(false, 5), Some((0.0, 1.0, 0.2)));
    }
}

#[test]
fn secondary_axis_keeps_headroom() {
    let mut c = chart(ChartType::Combo);
    c.series[0].secondary_axis = true;
    c.series[0].kind = Some(ChartType::Column);
    assert_eq!(c.axis_scale(true, 6), Some((0.0, 6.0, 1.0)));
}

#[test]
fn file_bounds_and_major_unit_override_automatic_scale() {
    let mut c = chart(ChartType::Bar);
    c.y_min = Some(-2.0);
    c.y_max = Some(8.0);
    c.y_major = Some(2.5);
    assert_eq!(c.axis_scale(false, 10), Some((-2.0, 8.0, 2.5)));
}

#[test]
fn removing_headroom_preserves_the_major_unit_on_tall_charts() {
    for kind in [ChartType::Column, ChartType::Bar] {
        let mut c = chart(kind);
        assert_eq!(c.axis_scale(false, 10), Some((0.0, 5.0, 1.0)));
        c.view3d = None;
        assert_eq!(c.axis_scale(false, 10), Some((0.0, 6.0, 1.0)));
    }
}
