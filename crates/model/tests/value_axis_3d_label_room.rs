//! How many automatic major intervals a vertical value axis gets in a 3-D chart drawn in perspective
//! (`c:view3D/c:rAngAx val="0"`, ECMA-376 Part 1 §21.2.2.228): PowerPoint spaces the labels along the
//! projected axis 1.6 label sizes apart (n + 1 labels for n intervals), more than on a 2-D chart.
//! Measured on PowerPoint's PDF export with 18 pt labels: a 132.5 pt projected label span gets 3
//! intervals (0..60 by 20 over data up to 44, not 0..50 by 10), a ~185 pt span keeps 5 (0..5 by 1).

use deckcraft_model::chart::value_axis_max_intervals_3d;

#[test]
fn perspective_value_axis_spaces_labels_like_powerpoint() {
    for (span, pt, want) in [(132.5, 18.0, 3), (95.5, 18.0, 2), (185.0, 18.0, 5), (125.6, 18.0, 3), (143.5, 18.0, 3), (144.5, 18.0, 4)] {
        assert_eq!(value_axis_max_intervals_3d(span, pt), want, "span {span} pt, labels {pt} pt");
    }
}

#[test]
fn perspective_value_axis_is_clamped_like_the_2d_rule() {
    assert_eq!(value_axis_max_intervals_3d(20.0, 18.0), 1);
    assert_eq!(value_axis_max_intervals_3d(2000.0, 10.0), 10);
    assert_eq!(value_axis_max_intervals_3d(0.0, 18.0), 2);
    assert_eq!(value_axis_max_intervals_3d(f64::NAN, 18.0), 2);
    assert_eq!(value_axis_max_intervals_3d(100.0, 0.0), 2);
}
