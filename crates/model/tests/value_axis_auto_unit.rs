//! PowerPoint's automatic major unit on a value axis, measured from PowerPoint's own renders:
//! the axis length is the distance between the lowest and highest tick-label centres.

use deckcraft_model::chart::{axis_scale, value_axis_max_intervals};

fn auto(lo: f64, hi: f64, axis_len: f64, label_pt: f64) -> (f64, f64, f64) {
    axis_scale(lo, hi, None, None, None, value_axis_max_intervals(axis_len, label_pt, false), true)
}

#[test]
fn tall_chart_uses_whole_units_not_halves() {
    // 12 pt labels, 327.5 pt axis, data 1.8..5.0: PowerPoint draws 0..6 in steps of 1.
    assert_eq!(auto(1.8, 5.0, 327.5, 11.97), (0.0, 6.0, 1.0));
}

#[test]
fn short_chart_uses_steps_of_two() {
    // 12 pt labels, 59.4 pt axis, same data: 0, 2, 4, 6.
    assert_eq!(auto(1.8, 5.0, 59.4, 11.97), (0.0, 6.0, 2.0));
}

#[test]
fn large_labels_keep_nine_intervals() {
    // 18 pt labels, 228.8 pt axis, data 1.2..8.2: 0..9 in steps of 1.
    assert_eq!(auto(1.2, 8.2, 228.8, 18.0), (0.0, 9.0, 1.0));
}

#[test]
fn vertical_count_is_capped_at_ten() {
    assert_eq!(value_axis_max_intervals(2000.0, 10.0, false), 10);
}

#[test]
fn horizontal_rule_is_unchanged() {
    assert_eq!(value_axis_max_intervals(600.0, 10.0, true), 10);
    assert_eq!(value_axis_max_intervals(2000.0, 10.0, true), 12);
    assert_eq!(value_axis_max_intervals(50.0, 10.0, true), 2);
}

#[test]
fn degenerate_inputs_give_two() {
    for (len, pt) in [(0.0, 12.0), (-5.0, 12.0), (f64::NAN, 12.0), (300.0, 0.0), (300.0, f64::INFINITY)] {
        assert_eq!(value_axis_max_intervals(len, pt, false), 2, "{len} {pt}");
    }
}

#[test]
fn short_vertical_axis_with_large_labels_keeps_one_interval() {
    // 18 pt labels on a 46 pt axis, data up to 5: PowerPoint draws only "0" and "10".
    assert_eq!(value_axis_max_intervals(46.0, 18.0, false), 1);
    assert_eq!(auto(1.8, 5.0, 46.0, 18.0), (0.0, 10.0, 10.0));
}
