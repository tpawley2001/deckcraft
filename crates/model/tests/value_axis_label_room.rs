//! PowerPoint's automatic major unit on a vertical value axis: every tick label needs 1.2 times its
//! size of axis length. Measured from PowerPoint's own renders; the axis length is the distance
//! between the lowest and highest tick-label centres.

use deckcraft_model::chart::{axis_scale, value_axis_max_intervals};

fn auto(lo: f64, hi: f64, axis_len: f64, label_pt: f64) -> (f64, f64, f64) {
    axis_scale(lo, hi, None, None, None, value_axis_max_intervals(axis_len, label_pt, false), true)
}

#[test]
fn short_axis_with_twelve_point_labels_uses_steps_of_five() {
    // 49.8 pt axis, 11.97 pt labels, data 1.8..5.0: PowerPoint draws 0, 5, 10.
    assert_eq!(value_axis_max_intervals(49.8, 11.97, false), 2);
    assert_eq!(auto(1.8, 5.0, 49.8, 11.97), (0.0, 10.0, 5.0));
}

#[test]
fn short_axis_with_large_labels_keeps_one_interval() {
    // 49 pt axis, 18 pt labels, data up to 5: PowerPoint draws only "0" and "10".
    assert_eq!(value_axis_max_intervals(49.0, 18.0, false), 1);
    assert_eq!(auto(1.8, 5.0, 49.0, 18.0), (0.0, 10.0, 10.0));
}

#[test]
fn measured_axes_keep_their_units() {
    // (axis length, label size, data low, data high) -> PowerPoint's (min, max, major unit).
    let rows = [
        (59.4, 11.97, 1.8, 5.0, (0.0, 6.0, 2.0)),
        (46.0, 18.0, 1.8, 5.0, (0.0, 10.0, 10.0)),
        (228.8, 18.0, 1.2, 8.2, (0.0, 9.0, 1.0)),
        (185.0, 11.97, 1.5, 4.5, (0.0, 5.0, 0.5)),
        (184.8, 11.97, 1.8, 12.3, (0.0, 14.0, 2.0)),
        (184.8, 11.97, 1.8, 7.5, (0.0, 8.0, 1.0)),
        (327.5, 11.97, 1.8, 5.0, (0.0, 6.0, 1.0)),
    ];
    for (len, pt, lo, hi, want) in rows {
        assert_eq!(auto(lo, hi, len, pt), want, "axis {len} pt, labels {pt} pt, data {lo}..{hi}");
    }
}

#[test]
fn interval_count_follows_label_room() {
    // n + 1 labels at 1.2 x their size must fit: n = floor(len / (1.2 * pt)) - 1, within 1..=10.
    let rows = [(49.8, 11.97, 2), (59.4, 11.97, 3), (228.8, 18.0, 9), (43.0, 18.0, 1), (500.0, 10.0, 10)];
    for (len, pt, want) in rows {
        assert_eq!(value_axis_max_intervals(len, pt, false), want, "axis {len} pt, labels {pt} pt");
    }
}
