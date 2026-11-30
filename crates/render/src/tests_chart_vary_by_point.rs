//! `c:varyColors` (ECMA-376 §21.2.2.227) gives each point of a single-series chart its own palette
//! colour, but PowerPoint ignores it for area charts (2-D and 3-D, any grouping), stock charts and
//! filled radar charts, and whenever the chart has more than one series ([MS-OI29500] 2.1.1571 c/d).

use deckcraft_model::Chart;
use deckcraft_model::chart::ChartType;

use crate::chart::{palette_len, varies_by_point};

fn single(kind: ChartType, vary: bool) -> Chart {
    let mut c = Chart::sample(kind);
    c.series.truncate(1);
    c.vary_colors = vary;
    c
}

#[test]
fn vary_colors_applies_only_where_powerpoint_varies_points() {
    let table = [
        (ChartType::Pie, true),
        (ChartType::Doughnut, true),
        (ChartType::Column, true),
        (ChartType::Bar, true),
        (ChartType::Line, true),
        (ChartType::Scatter, true),
        (ChartType::Radar, true),
        (ChartType::Area, false),
        (ChartType::StackedArea, false),
        (ChartType::PercentArea, false),
        (ChartType::Stock, false),
        (ChartType::FilledRadar, false),
        (ChartType::Waterfall, false),
    ];
    for (kind, want) in table {
        let c = single(kind, true);
        assert_eq!(c.series.len(), 1, "{kind:?} sample should keep one series");
        assert_eq!(varies_by_point(&c), want, "{kind:?} with varyColors on");
        assert!(!varies_by_point(&single(kind, false)), "{kind:?} with varyColors off");
    }
}

#[test]
fn vary_colors_is_ignored_with_several_series() {
    let mut c = Chart::sample(ChartType::Column);
    c.vary_colors = true;
    if c.series.len() < 2 {
        let s = c.series[0].clone();
        c.series.push(s);
    }
    assert!(!varies_by_point(&c));
}

#[test]
fn single_series_area_with_vary_colors_spreads_the_palette_over_series_not_categories() {
    let mut c = single(ChartType::Area, true);
    c.categories = vec!["A".into(), "B".into(), "C".into(), "D".into()];
    c.series[0].values = vec![Some(1.0), Some(2.0), Some(3.0), Some(4.0)];
    assert_eq!(palette_len(&c), 1);
    // A 3-D area chart reads as the same kind: still one colour.
    c.view3d = Some(Default::default());
    assert_eq!(palette_len(&c), 1);
    // A single-series column chart keeps varying by category.
    c.kind = ChartType::Column;
    c.view3d = None;
    assert_eq!(palette_len(&c), 4);
}
