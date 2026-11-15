//! PowerPoint's default 3-D clustered column chart (`c:bar3DChart`, col/standard/box, `c:view3D`
//! with only `c:perspective val="30"`, ECMA-376 Part 1 §21.2.2.228), 18 pt chart text, automatic
//! right legend (§21.2.2.94, empty `c:layout`), depth axis labels shown, in a 648 x 356.37 pt frame.
//! Measured on PowerPoint's PDF export (ink boxes at 144 dpi): compared with the layout before this
//! change, PowerPoint draws the legend 9 pt further right, the category labels ~6 pt lower, the
//! value labels 4 pt further left and the depth labels 3 pt further right. Expected values are the
//! positions before the change (`BEFORE`, recorded from this crate) plus PowerPoint's measured move.

use std::sync::Arc;

use deckcraft_model::chart::{ChartType, Series, View3d};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};

use crate::place_slide;

const W: f64 = 648.0;
/// 4525963 EMU.
const H: f64 = 356.375_039;
const TOL: f64 = 1.5;

fn chart() -> Chart {
    let mut c = Chart::sample(ChartType::Column);
    c.title = None;
    c.legend = Some("r".into());
    c.text_size = Some(18.0);
    // `c:grouping val="standard"`: one depth row per series, with the depth axis labels.
    c.view3d = Some(View3d { series_rows: true, ..Default::default() });
    c.categories = (1..=4).map(|i| format!("Category {i}")).collect();
    let vals = [[4.3, 2.5, 3.5, 4.5], [2.4, 4.4, 1.8, 2.8], [2.0, 2.0, 3.0, 5.0]];
    c.series = vals
        .iter()
        .enumerate()
        .map(|(i, v)| Series { name: format!("Series {}", i + 1), values: v.iter().map(|x| Some(*x)).collect(), ..Default::default() })
        .collect();
    c
}

/// Each placed text: (text, frame-local start x, top y).
fn texts() -> Vec<(String, f64, f64)> {
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(0.0, 0.0, W, H)), kind: ShapeKind::Chart(Box::new(chart())), ..Default::default() };
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    place_slide(&p, 0)
        .texts
        .iter()
        .filter_map(|t| {
            let g = t.layout.runs.iter().find_map(|r| r.glyphs.first())?;
            let at = t.transform * kurbo::Point::new(g.1, g.2);
            Some((t.body.text().trim().to_string(), at.x, at.y))
        })
        .collect()
}

/// The text `s` whose start x is on the given side of 520 pt (legend entries are right of it,
/// the depth axis' series labels left of it).
fn find(all: &[(String, f64, f64)], s: &str, legend: bool) -> (f64, f64) {
    all.iter().find(|t| t.0 == s && (t.1 > 520.0) == legend).map(|t| (t.1, t.2)).unwrap_or_else(|| panic!("{s:?} (legend {legend}) not in {all:?}"))
}

/// (text, legend entry?, start x before, baseline y before, PowerPoint's x move, y move).
const CASES: [(&str, bool, f64, f64, f64, f64); 6] = [
    ("Series 1", true, 559.329_727, 154.740_821, 9.0, 2.0),
    ("Category 1", false, 43.260_648, 284.002_419, 0.0, 6.5),
    ("Category 4", false, 319.124_474, 321.841_054, 0.0, 5.5),
    ("5", false, 15.358_497, 74.102_873, -4.0, 0.5),
    ("0", false, 24.464_531, 256.590_646, -4.0, 2.0),
    ("Series 1", false, 440.477_486, 288.441_329, 3.0, 1.0),
];

fn check(pick: impl Fn(&str, bool) -> bool) {
    let all = texts();
    for (s, legend, x0, y0, dx, dy) in CASES.into_iter().filter(|c| pick(c.0, c.1)) {
        let (x, y) = find(&all, s, legend);
        assert!(
            (x - (x0 + dx)).abs() <= TOL && (y - (y0 + dy)).abs() <= TOL,
            "{s:?} (legend {legend}) at ({x:.2}, {y:.2}); PowerPoint ({:.2}, {:.2})",
            x0 + dx,
            y0 + dy
        );
    }
}

#[test]
fn right_legend_sits_where_powerpoint_puts_it_in_a_shorter_frame() {
    check(|_, legend| legend);
}

#[test]
fn category_labels_sit_as_far_below_the_floor_as_powerpoints() {
    check(|s, _| s.starts_with("Category"));
}

#[test]
fn value_labels_sit_as_far_left_of_the_wall_as_powerpoints() {
    check(|s, _| s == "5" || s == "0");
}

#[test]
fn depth_axis_labels_sit_where_powerpoint_puts_them() {
    check(|s, legend| s == "Series 1" && !legend);
}
