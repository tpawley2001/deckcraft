//! A box and whisker chart's automatic value axis below zero: PowerPoint starts it at a multiple of
//! the major unit at or below the lowest point and ends it at a multiple at or above the highest
//! (measured: a chart reaching -78 and 128 gets -100..150 by 50), as a column chart's axis does.

use deckcraft_model::Chart;
use deckcraft_model::chart::ChartType;

use crate::chartex::box_view;

/// A box chart with one group per category and one series per entry of `series`.
fn boxes(series: &[&[f64]]) -> Chart {
    let mut c = Chart::sample(ChartType::BoxWhisker);
    let n = series.iter().map(|s| s.len()).max().unwrap_or(0);
    c.categories = (0..n).map(|i| format!("Category {}", i % 3 + 1)).collect();
    let proto = c.series[0].clone();
    c.series = series
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let mut s = proto.clone();
            s.name = format!("Series {}", i + 1);
            s.values = v.iter().map(|v| Some(*v)).collect();
            s
        })
        .collect();
    c.y_min = None;
    c.y_max = None;
    c.y_major = None;
    c
}

fn scale(c: &Chart) -> (f64, f64, f64) {
    let (view, _) = box_view(c);
    view.axis_scale(false, 6).expect("a box chart has a value axis")
}

fn extremes(series: &[&[f64]]) -> (f64, f64) {
    let all = series.iter().flat_map(|s| s.iter().copied());
    all.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)))
}

fn multiple(v: f64, unit: f64) -> bool {
    let k = v / unit;
    (k - k.round()).abs() < 1e-9
}

#[test]
fn reaching_minus_78_and_128_the_axis_is_minus_100_to_150_by_50() {
    let s1: &[f64] = &[-25.0, 45.0, -10.0, -78.0, 45.0, 5.0, -22.0, 0.0, 44.0];
    let s2: &[f64] = &[-28.0, 2.0, 12.0, 30.0, -12.0, 40.0, 128.0, 8.0, 25.0];
    let s3: &[f64] = &[-25.0, 90.0, -18.0, 42.0, 50.0, 30.0, 10.0, -8.0, 47.0];
    let series = [s1, s2, s3];
    let (lo, hi) = extremes(&series);
    assert_eq!((lo, hi), (-78.0, 128.0));
    assert_eq!(scale(&boxes(&series)), (-100.0, 150.0, 50.0));
}

#[test]
fn below_zero_the_bounds_are_whole_major_units_around_the_data() {
    let cases: [&[&[f64]]; 3] =
        [&[&[-3.2, 1.0, 4.5, 2.0, 7.9, 0.5]], &[&[-0.37, 0.12, 0.8, -0.05], &[0.4, 0.9, -0.2, 0.1]], &[&[-780.0, 120.0, 330.0, 2400.0, 15.0, -40.0]]];
    for series in cases {
        let (lo, hi) = extremes(series);
        let (min, max, unit) = scale(&boxes(series));
        assert!(unit > 0.0, "{series:?}: unit {unit}");
        assert!(multiple(min, unit) && multiple(max, unit), "{series:?}: {min}..{max} by {unit}");
        assert!(min <= lo && lo < min + unit, "{series:?}: min {min} for lowest {lo} (unit {unit})");
        assert!(max - unit < hi && hi <= max, "{series:?}: max {max} for highest {hi} (unit {unit})");
    }
}

#[test]
fn a_minimum_the_file_gives_is_kept() {
    let series: [&[f64]; 1] = [&[-78.0, -20.0, 0.0, 20.0, 45.0, 128.0]];
    let mut c = boxes(&series);
    c.y_min = Some(-90.0);
    assert_eq!(scale(&c).0, -90.0);
}

#[test]
fn all_positive_data_starts_at_zero() {
    let series: [&[f64]; 1] = [&[12.0, 30.0, 45.0, 18.0, 27.0, 60.0]];
    let (min, max, unit) = scale(&boxes(&series));
    assert_eq!(min, 0.0);
    assert!(max >= 60.0 && multiple(max, unit), "{max} by {unit}");
}
