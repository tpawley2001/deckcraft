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

fn auto_h(lo: f64, hi: f64, axis_len: f64, label_pt: f64) -> (f64, f64, f64) {
    axis_scale(lo, hi, None, None, None, value_axis_max_intervals(axis_len, label_pt, true), true)
}

#[test]
fn horizontal_axis_allows_one_interval_per_3_label_heights() {
    // floor(axis_len / (3.0 * label_pt)), at least 2 and at most 10. PowerPoint draws data up to 4.3
    // on a 273.9 pt axis with 18 pt labels as 0..5 by 1, so that axis allows 5 intervals (was 4 here,
    // derived from the 3.1 fit); data to 5.0 there still needs 0..6 and steps by 2 (test below).
    assert_eq!(value_axis_max_intervals(273.9, 18.0, true), 5);
    assert_eq!(value_axis_max_intervals(311.5, 18.0, true), 5);
    assert_eq!(value_axis_max_intervals(345.0, 11.97, true), 9);
    assert_eq!(value_axis_max_intervals(2000.0, 10.0, true), 10);
    assert_eq!(value_axis_max_intervals(50.0, 10.0, true), 2);
}

#[test]
fn bar_chart_with_18pt_labels_steps_by_two() {
    // PowerPoint: data 1.8..5.0, 18 pt labels, 273.9 pt axis -> 0, 2, 4, 6 (not 0, 5, 10).
    assert_eq!(auto_h(1.8, 5.0, 273.9, 18.0), (0.0, 6.0, 2.0));
    // Data up to 8.2 on a 311.5 pt axis -> 0..10 by 2 (not by 1, nor by 5).
    assert_eq!(auto_h(1.2, 8.2, 311.5, 18.0), (0.0, 10.0, 2.0));
}

#[test]
fn bar_chart_with_12pt_labels() {
    // 12 pt labels, 345 pt axis, data 1.8..5.0 -> 0..6 by 1.
    assert_eq!(auto_h(1.8, 5.0, 345.0, 11.97), (0.0, 6.0, 1.0));
    // Stacked totals up to 12.3 on 341.6 pt -> 0..14 by 2 (by 1 would need 13 intervals).
    assert_eq!(auto_h(1.8, 12.3, 341.6, 11.97), (0.0, 14.0, 2.0));
    // 556 pt axis, data 1.8..5.0 -> still 0..6 by 1 (0..5.5 by 0.5 would be 11 intervals: capped at 10).
    assert_eq!(auto_h(1.8, 5.0, 556.0, 11.97), (0.0, 6.0, 1.0));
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
