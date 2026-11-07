//! A 3-D column chart's automatic value axis stops at the data maximum rounded up to the major unit,
//! with no 5 % headroom, as PowerPoint draws it (measured from its PDF exports: data max 5 gives 0..5,
//! data max 90 gives 0..90). 2-D charts keep the headroom (data max 5 gives 0..6).

use deckcraft_model::chart::{Chart, ChartType, Series, View3d};

fn chart(kind: ChartType, values: &[&[f64]], three_d: bool) -> Chart {
    let mut c = Chart::sample(kind);
    c.categories = (1..=values[0].len()).map(|i| format!("Category {i}")).collect();
    c.series = values
        .iter()
        .enumerate()
        .map(|(i, v)| Series { name: format!("Series {}", i + 1), values: v.iter().map(|x| Some(*x)).collect(), ..Default::default() })
        .collect();
    c.view3d = three_d.then(|| View3d { perspective: 30.0, ..Default::default() });
    c
}

const FIVE: &[&[f64]] = &[&[4.3, 2.5, 3.5, 4.5], &[2.4, 4.4, 1.8, 2.8], &[2.0, 2.0, 3.0, 5.0]];
const NINETY: &[&[f64]] = &[&[20.4, 27.4, 90.0, 20.4], &[30.6, 38.6, 34.6, 31.6], &[45.9, 46.9, 45.0, 43.9]];

#[test]
fn three_d_column_max_5_stops_at_5() {
    assert_eq!(chart(ChartType::Column, FIVE, true).axis_scale(false, 6), Some((0.0, 5.0, 1.0)));
}

#[test]
fn three_d_column_max_90_stops_at_90() {
    assert_eq!(chart(ChartType::Column, NINETY, true).axis_scale(false, 10), Some((0.0, 90.0, 10.0)));
}

#[test]
fn three_d_bar_max_5_stops_at_5() {
    assert_eq!(chart(ChartType::Bar, FIVE, true).axis_scale(false, 6), Some((0.0, 5.0, 1.0)));
}

#[test]
fn two_d_column_keeps_headroom() {
    assert_eq!(chart(ChartType::Column, FIVE, false).axis_scale(false, 6), Some((0.0, 6.0, 1.0)));
    assert_eq!(chart(ChartType::Column, NINETY, false).axis_scale(false, 10), Some((0.0, 100.0, 10.0)));
}

#[test]
fn file_maximum_still_wins_in_3d() {
    let mut c = chart(ChartType::Column, FIVE, true);
    c.y_max = Some(8.0);
    assert_eq!(c.axis_scale(false, 8).map(|s| s.1), Some(8.0));
}
