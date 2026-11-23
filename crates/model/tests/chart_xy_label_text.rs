//! Data label text of scatter and bubble points (`Chart::xy_label_text`). On these charts a
//! point's "category name" (`c:showCatName`, ECMA-376 Part 1 §21.2.2.189) is its X value:
//! PowerPoint labels a point at X 82, Y 8.5 (Y format `#,##0.0`) "82, 8.5" when the labels show
//! the category name and the value with no `c:separator`.

use deckcraft_model::Chart;
use deckcraft_model::chart::{ChartType, LabelParts, Series};

fn chart(parts: Option<LabelParts>, labels: bool) -> (Chart, Series) {
    let mut c = Chart::sample(ChartType::Scatter);
    c.data_labels = labels;
    c.label_parts = parts;
    let s = Series {
        name: "Set A".into(),
        x_values: vec![Some(82.0), Some(21.0), Some(30.0)],
        values: vec![Some(8.5), Some(6.7), None],
        number_format: Some("#,##0.0".into()),
        ..Default::default()
    };
    c.series = vec![s.clone()];
    (c, s)
}

fn parts(series_name: bool, category: bool, value: bool, separator: Option<&str>) -> Option<LabelParts> {
    Some(LabelParts { series_name, category, value, percent: false, separator: separator.map(str::to_string) })
}

#[test]
fn category_and_value_give_x_then_y() {
    let (c, s) = chart(parts(false, true, true, None), true);
    assert_eq!(c.xy_label_text(&s, 0).as_deref(), Some("82, 8.5"));
    assert_eq!(c.xy_label_text(&s, 1).as_deref(), Some("21, 6.7"));
}

#[test]
fn value_only_is_the_y_value() {
    let (c, s) = chart(parts(false, false, true, None), true);
    assert_eq!(c.xy_label_text(&s, 0).as_deref(), Some("8.5"));
    // No label parts at all: the value only, as today.
    let (c, s) = chart(None, true);
    assert_eq!(c.xy_label_text(&s, 0).as_deref(), Some("8.5"));
}

#[test]
fn series_name_comes_first_and_the_separator_is_kept() {
    let (c, s) = chart(parts(true, true, true, Some("; ")), true);
    assert_eq!(c.xy_label_text(&s, 0).as_deref(), Some("Set A; 82; 8.5"));
    let (c, s) = chart(parts(false, true, false, None), true);
    assert_eq!(c.xy_label_text(&s, 1).as_deref(), Some("21"));
}

#[test]
fn points_without_x_values_are_numbered_from_one() {
    let (mut c, mut s) = chart(parts(false, true, true, None), true);
    s.x_values.clear();
    c.series = vec![s.clone()];
    assert_eq!(c.xy_label_text(&s, 1).as_deref(), Some("2, 6.7"));
}

#[test]
fn no_label_without_labels_or_a_value() {
    let (c, s) = chart(parts(false, true, true, None), false);
    assert_eq!(c.xy_label_text(&s, 0), None, "labels off");
    let (c, s) = chart(parts(false, true, true, None), true);
    assert_eq!(c.xy_label_text(&s, 2), None, "the point has no Y value");
}
