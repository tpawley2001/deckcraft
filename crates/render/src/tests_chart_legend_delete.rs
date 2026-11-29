//! A legend entry the file deletes (`c:legendEntry/c:delete`, ECMA-376 Part 1 §21.2.2.94 and
//! §21.2.2.40) is left out of the legend; the other entries are still drawn, and with every entry
//! deleted the chart draws as it does without a legend.
use crate::Image;
use crate::{RenderOpts, render_slide};
use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, LegendEntry, Series};
use deckcraft_model::{Chart, ColorRef, Fill, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use std::sync::Arc;

const RED: (u8, u8, u8) = (220, 0, 0);
const BLUE: (u8, u8, u8) = (0, 0, 220);

/// A two-series column chart (red, then blue) with a bottom legend, its entries `deleted` removed.
fn draw(legend: bool, deleted: &[u32]) -> Image {
    let series = |name: &str, (r, g, b): (u8, u8, u8), values: [f64; 3]| Series {
        name: name.into(),
        values: values.iter().map(|v| Some(*v)).collect(),
        fill: Some(Fill::Solid { color: ColorRef::rgb(Rgba::rgb(r, g, b)) }),
        ..Default::default()
    };
    let c = Chart {
        kind: ChartType::Column,
        categories: ["A", "B", "C"].iter().map(ToString::to_string).collect(),
        series: vec![series("Red", RED, [1.0, 2.0, 3.0]), series("Blue", BLUE, [3.0, 2.0, 1.0])],
        legend: legend.then(|| "b".to_string()),
        legend_entries: deleted.iter().map(|&idx| LegendEntry { idx, deleted: true, ..Default::default() }).collect(),
        ..Default::default()
    };
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes =
        vec![Shape { id: ShapeId(901), xfrm: Some(Xfrm::new(0.0, 0.0, 480.0, 300.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() }];
    render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() })
}

/// Pixels near `rgb` below `y0`, where the bottom legend sits.
fn ink(img: &Image, y0: u32, (r, g, b): (u8, u8, u8)) -> usize {
    (y0..300u32).flat_map(|y| (0..480u32).map(move |x| (x, y))).filter(|&(x, y)| ink_at(img, x, y, (r, g, b))).count()
}

/// Where the legend starts: below the plot's columns (the last pixel row with more series ink
/// than a legend key is wide).
fn legend_top(img: &Image) -> u32 {
    let series_ink = |y: u32| (0..480u32).filter(|&x| [RED, BLUE].iter().any(|&c| ink_at(img, x, y, c))).count();
    (0..300u32).rev().find(|&y| series_ink(y) > 30).map_or(0, |y| y + 1)
}

fn ink_at(img: &Image, x: u32, y: u32, (r, g, b): (u8, u8, u8)) -> bool {
    let near = |a: u8, b: u8| a.abs_diff(b) < 40;
    let p = img.pixel(x, y);
    near(p[0], r) && near(p[1], g) && near(p[2], b)
}

#[test]
fn a_deleted_legend_entry_is_not_drawn_and_the_others_are() {
    let all = draw(true, &[]);
    let y0 = legend_top(&all);
    assert!(ink(&all, y0, RED) > 0 && ink(&all, y0, BLUE) > 0, "both keys are drawn in the full legend (from y {y0})");
    let one = draw(true, &[1]);
    assert_eq!(ink(&one, y0, BLUE), 0, "the deleted entry's key is not drawn");
    assert!(ink(&one, y0, RED) > 0, "the other entry's key still is");
    // Its series is still plotted.
    assert!(ink(&one, 0, BLUE) > 0, "the series of the deleted entry is still drawn");
}

#[test]
fn with_every_entry_deleted_no_legend_is_drawn() {
    let none = draw(false, &[]);
    let gone = draw(true, &[0, 1]);
    assert!(gone.pixels == none.pixels, "the chart draws as it does without a legend");
    assert_ne!(draw(true, &[]).pixels, none.pixels, "a legend changes the drawing");
}
