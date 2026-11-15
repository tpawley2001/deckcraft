//! A 3-D column chart (`c:bar3DChart`) with an automatic right legend (`c:legendPos val="r"`,
//! ECMA-376 Part 1, 21.2.2.94; empty `c:layout`, 21.2.2.88) puts the legend where PowerPoint puts
//! it: the widest entry's text ends 19.1 pt inside the frame's right edge at 18 pt text (measured
//! on PowerPoint's PDF export of a 648 x 452.7 pt chart). The plot, other legend positions and
//! 2-D charts stay as they were (values recorded before the change, frame-local points).

use std::sync::Arc;

use deckcraft_model::chart::{ChartType, View3d};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};

use crate::place_slide;

const W: f64 = 648.0;
const H: f64 = 452.7;
/// PowerPoint's gap between the legend text's end and the frame's right edge at 18 pt.
const PP_END_GAP: f64 = 19.1;

fn chart(kind: ChartType, view: bool, legend: &str) -> Chart {
    let mut c = Chart::sample(kind);
    c.title = None;
    c.legend = Some(legend.into());
    c.text_size = Some(18.0);
    c.view3d = view.then(View3d::default);
    c
}

/// Each placed text: (text, frame-local start x, end x, top y).
fn texts(c: Chart) -> Vec<(String, f64, f64, f64)> {
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(0.0, 0.0, W, H)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    place_slide(&p, 0)
        .texts
        .iter()
        .filter_map(|t| {
            let g = t.layout.runs.iter().find_map(|r| r.glyphs.first())?;
            let at = t.transform * kurbo::Point::new(g.1, g.2);
            Some((t.body.text().trim().to_string(), at.x, at.x + t.layout.content_width, at.y))
        })
        .collect()
}

fn get<'a>(all: &'a [(String, f64, f64, f64)], s: &str) -> &'a (String, f64, f64, f64) {
    all.iter().find(|t| t.0 == s).unwrap_or_else(|| panic!("{s:?} not in {all:?}"))
}

/// The legend entries' common start and their widest text's end.
fn legend(all: &[(String, f64, f64, f64)]) -> (f64, f64) {
    let entries: Vec<_> = ["Series 1", "Series 2", "Series 3"].iter().map(|s| get(all, s)).collect();
    let start = entries[0].1;
    for e in &entries {
        assert!((e.1 - start).abs() < 0.01, "entries left-aligned: {entries:?}");
    }
    (start, entries.iter().map(|e| e.2).fold(0.0, f64::max))
}

/// The plot's category and value labels of the 3-D column chart with a right legend, before the change
/// (recorded from this crate; D0494 moved them by PowerPoint's measured 3-D label distances).
const PLOT_3D_R: [(&str, f64, f64); 4] =
    [("Q1", 84.429_612, 376.908_166), ("Q4", 390.476_744, 419.969_199), ("0", 22.121_761, 343.298_043), ("6", 8.857_891, 47.118_932)];

#[test]
fn right_legend_of_a_3d_column_chart_ends_at_powerpoints_margin() {
    let all = texts(chart(ChartType::Column, true, "r"));
    let (start, end) = legend(&all);
    assert!((end - (W - PP_END_GAP)).abs() <= 1.5, "legend text ends at {end:.2} (PowerPoint {:.2}); {all:?}", W - PP_END_GAP);
    // Was 532.08, ~49 pt short of PowerPoint's place.
    assert!(start > 545.0, "legend starts at {start:.2}");
    // Entries step by PowerPoint's row pitch, vertically: 1.20874 x 18 + 6.00311 = 27.76 pt.
    let (y1, y2) = (get(&all, "Series 1").3, get(&all, "Series 2").3);
    assert!((y2 - y1 - 27.760_43).abs() < 0.01, "pitch {}", y2 - y1);
}

#[test]
fn right_legend_of_a_3d_area_chart_ends_at_powerpoints_margin() {
    let all = texts(chart(ChartType::Area, true, "r"));
    let (_, end) = legend(&all);
    assert!((end - (W - PP_END_GAP)).abs() <= 1.5, "legend text ends at {end:.2}; {all:?}");
}

#[test]
fn the_3d_plot_stays_where_it_was() {
    for overlay in [false, true] {
        let mut c = chart(ChartType::Column, true, "r");
        c.legend_overlay = overlay;
        let all = texts(c);
        let (_, end) = legend(&all);
        assert!((end - (W - PP_END_GAP)).abs() <= 1.5, "overlay {overlay}: legend text ends at {end:.2}");
        if overlay {
            continue;
        }
        for (s, x, y) in PLOT_3D_R {
            let t = get(&all, s);
            assert!((t.1 - x).abs() <= 0.5 && (t.3 - y).abs() <= 0.5, "{s:?} at ({:.2}, {:.2}), was ({x:.2}, {y:.2})", t.1, t.3);
        }
    }
}

#[test]
fn left_and_bottom_3d_legends_are_unchanged() {
    let all = texts(chart(ChartType::Column, true, "l"));
    // Text start follows the legend key (0.5493 x 18 pt) and gap (0.25 x 18 pt), D0467; was 43.92.
    assert!((legend(&all).0 - 40.3074).abs() <= 0.01, "{all:?}");
    let all = texts(chart(ChartType::Column, true, "b"));
    // Entries are 3.6 pt narrower each with the smaller key and gap (D0467); were 180 / 288 / 396.
    for (s, x) in [("Series 1", 181.8063), ("Series 2", 286.1937), ("Series 3", 390.5811)] {
        assert!((get(&all, s).1 - x).abs() <= 0.01, "{s:?}: {all:?}");
    }
}

#[test]
fn a_long_3d_legend_entry_does_not_move_left_of_its_block() {
    let mut c = chart(ChartType::Column, true, "r");
    c.series[0].name = "A very long series name that is wider than the legend allows".into();
    let all = texts(c);
    let start = get(&all, "Series 2").1;
    // The block is capped at 40 % of the width: its entries start no further left than that.
    assert!(start >= W * 0.6 - 30.0, "legend starts at {start:.2}");
}

#[test]
fn two_d_and_line_3d_right_legends_are_unchanged() {
    // A line chart with `c:view3D` (`c:line3DChart`) is drawn by the 2-D path, with its legend.
    for (kind, view) in [(ChartType::Column, false), (ChartType::Line, false), (ChartType::Line, true)] {
        let all = texts(chart(kind, view, "r"));
        let (start, end) = legend(&all);
        assert!((start - 567.969_727).abs() <= 0.01, "{kind:?} {view}: start {start:.3}");
        assert!((end - (W - 10.5)).abs() <= 0.01, "{kind:?} {view}: end {end:.3}");
    }
}
