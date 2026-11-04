//! A multi-level category axis (`c:multiLvlStrRef`) is drawn as PowerPoint draws it: the leaf
//! labels next to the axis (turned to read bottom to top when the longest does not fit its
//! band), a band per outer level with each group's label centred on its span, and separators in
//! the axis line's colour from the axis down, longer for outer groups. The plot shrinks so the
//! bands fit inside the chart. Asserted as rules, not as the measured deck's positions.

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, Series};
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

const SCALE: f64 = 2.0;
const W: f64 = 520.0;
const H: f64 = 440.0;
const AXIS: Rgba = Rgba { r: 0xE0, g: 0x10, b: 0x10, a: 255 };
const TEXT: Rgba = Rgba { r: 0x10, g: 0xA0, b: 0x10, a: 255 };
const BAR: Rgba = Rgba { r: 0x20, g: 0x30, b: 0xC0, a: 255 };

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(ToString::to_string).collect()
}

fn chart(kind: ChartType) -> Chart {
    let mut c = Chart::sample(kind);
    c.title = None;
    c.legend = None;
    c.gridlines = false;
    c.text_size = Some(18.0);
    c.text_color = Some(ColorRef::rgb(TEXT));
    c.cat_axis_line = Some(Line::solid(ColorRef::rgb(AXIS), 1.0));
    c.categories = s(&["SF", "LA", "NY", "Albany", "London", "Surrey", "Glasgow", "Edinburgh"]);
    c.category_levels = vec![s(&["CA", "", "NY", "", "GB", "", "Scotland", ""]), s(&["US", "", "", "", "UK", "", "", ""])];
    c.y_min = Some(0.0);
    c.y_max = Some(10.0);
    c.series = vec![Series {
        name: "S".into(),
        values: (1..=8).map(|v| Some(f64::from(v))).collect(),
        fill: Some(Fill::solid(ColorRef::rgb(BAR))),
        ..Default::default()
    }];
    c
}

fn render(c: Chart) -> Image {
    let sh = Shape { id: ShapeId(7), xfrm: Some(Xfrm::new(0.0, 0.0, W, H)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn is(img: &Image, x: u32, y: u32, c: Rgba) -> bool {
    if x >= img.width || y >= img.height {
        return false;
    }
    let p = img.pixel(x, y);
    p[0].abs_diff(c.r) <= 40 && p[1].abs_diff(c.g) <= 40 && p[2].abs_diff(c.b) <= 40
}

/// Pixel indices as runs (in points), joining gaps of up to 6 pt (between letters).
fn runs(v: impl Iterator<Item = u32>) -> Vec<(f64, f64)> {
    let mut out: Vec<(u32, u32)> = vec![];
    for i in v {
        match out.last_mut() {
            Some(r) if i <= r.1 + 12 => r.1 = i,
            _ => out.push((i, i)),
        }
    }
    out.into_iter().map(|(a, b)| (f64::from(a) / SCALE, f64::from(b + 1) / SCALE)).collect()
}

/// A column chart's category axis: the axis line's y, and each separator's (x, bottom y).
fn column_axis(img: &Image) -> (f64, Vec<(f64, f64)>) {
    // The axis line: the widest row of axis colour.
    let (axis_row, _) = (0..img.height).map(|y| (y, (0..img.width).filter(|&x| is(img, x, y, AXIS)).count())).max_by_key(|r| r.1).expect("rows");
    let below = axis_row + 4;
    let cols = (0..img.width).filter(|&x| is(img, x, below, AXIS));
    let seps = runs(cols)
        .into_iter()
        .map(|(x0, x1)| {
            let px = ((x0 + x1) / 2.0 * SCALE) as u32;
            let bottom = (below..img.height).take_while(|&y| is(img, px, y, AXIS)).last().unwrap_or(below);
            ((x0 + x1) / 2.0, f64::from(bottom + 1) / SCALE)
        })
        .collect();
    (f64::from(axis_row) / SCALE, seps)
}

/// The x runs of text ink between y0 and y1 (points), between x0 and x1.
fn ink_x(img: &Image, (x0, x1): (f64, f64), (y0, y1): (f64, f64)) -> Vec<(f64, f64)> {
    let (x0, x1, y0, y1) = ((x0 * SCALE) as u32, (x1 * SCALE) as u32, (y0 * SCALE) as u32, (y1 * SCALE) as u32);
    runs((x0..x1).filter(|&x| (y0..y1).any(|y| is(img, x, y, TEXT))))
}

fn ink_y(img: &Image, (x0, x1): (f64, f64), (y0, y1): (f64, f64)) -> Vec<(f64, f64)> {
    let (x0, x1, y0, y1) = ((x0 * SCALE) as u32, (x1 * SCALE) as u32, (y0 * SCALE) as u32, (y1 * SCALE) as u32);
    runs((y0..y1).filter(|&y| (x0..x1).any(|x| is(img, x, y, TEXT))))
}

#[test]
fn separators_reach_each_groups_level() {
    let img = render(chart(ChartType::Column));
    let (axis, seps) = column_axis(&img);
    assert_eq!(seps.len(), 9, "a separator at every category boundary and both ends: {seps:?}");
    let len: Vec<f64> = seps.iter().map(|s| s.1 - axis).collect();
    let (leaf, l1, l2) = (len[1], len[2], len[0]);
    assert!(leaf + 10.0 < l1 && l1 + 10.0 < l2, "leaf {leaf} < level 1 {l1} < level 2 {l2}");
    for (i, l) in len.iter().enumerate() {
        let want = match i {
            0 | 4 | 8 => l2,
            2 | 6 => l1,
            _ => leaf,
        };
        assert!((l - want).abs() < 1.5, "separator {i}: {l} pt, want {want}");
    }
    // Nothing below the chart, and the bars stay above the axis.
    assert!(seps.iter().all(|s| s.1 <= H), "{seps:?}");
    let bar_bottom = (0..img.height).rev().find(|&y| (0..img.width).any(|x| is(&img, x, y, BAR))).expect("bars");
    assert!(f64::from(bar_bottom) / SCALE <= axis + 1.0, "bars end at the axis");
}

#[test]
fn group_labels_are_centred_on_their_spans() {
    let img = render(chart(ChartType::Column));
    let (axis, seps) = column_axis(&img);
    let x = |i: usize| seps[i].0;
    let (leaf_bottom, l1_bottom, l2_bottom) = (seps[1].1, seps[2].1, seps[0].1);
    let _ = axis;
    let l1 = ink_x(&img, (x(0) + 1.0, x(8) - 1.0), (leaf_bottom + 1.0, l1_bottom - 1.0));
    assert_eq!(l1.len(), 4, "CA NY GB Scotland: {l1:?}");
    for (k, r) in l1.iter().enumerate() {
        let span = (x(2 * k) + x(2 * k + 2)) / 2.0;
        assert!(((r.0 + r.1) / 2.0 - span).abs() <= 2.0, "level-1 label {k} at {r:?}, span centre {span}");
    }
    let l2 = ink_x(&img, (x(0) + 1.0, x(8) - 1.0), (l1_bottom + 1.0, l2_bottom - 1.0));
    assert_eq!(l2.len(), 2, "US UK: {l2:?}");
    for (k, r) in l2.iter().enumerate() {
        let span = (x(4 * k) + x(4 * k + 4)) / 2.0;
        assert!(((r.0 + r.1) / 2.0 - span).abs() <= 2.0, "level-2 label {k} at {r:?}, span centre {span}");
    }
}

#[test]
fn leaf_labels_turn_when_the_longest_does_not_fit() {
    let img = render(chart(ChartType::Column));
    let (axis, seps) = column_axis(&img);
    // "Edinburgh", the last leaf: taller than wide, centred on its band.
    let (x0, x1) = (seps[7].0 + 1.0, seps[8].0 - 1.0);
    let ys = ink_y(&img, (x0, x1), (axis + 1.0, seps[7].1));
    let xs = ink_x(&img, (x0, x1), (axis + 1.0, seps[7].1));
    let (h, w) = (ys.last().expect("ink").1 - ys[0].0, xs.last().expect("ink").1 - xs[0].0);
    assert!(h > 2.0 * w, "turned: {w} wide, {h} tall");
    let mid = (xs[0].0 + xs.last().expect("ink").1) / 2.0;
    assert!((mid - (x0 + x1) / 2.0).abs() <= 2.0, "centred on its band: {mid}");
    // Short leaves that fit stay across.
    let mut c = chart(ChartType::Column);
    c.categories = s(&["a", "b", "c", "d", "e", "f", "g", "h"]);
    let img = render(c);
    let (axis, seps) = column_axis(&img);
    let ys = ink_y(&img, (seps[0].0 + 1.0, seps[1].0 - 1.0), (axis + 1.0, seps[1].1));
    let xs = ink_x(&img, (seps[0].0 + 1.0, seps[1].0 - 1.0), (axis + 1.0, seps[1].1));
    assert!(ys.len() == 1 && xs.len() == 1 && ys[0].1 - ys[0].0 < 20.0, "a single leaf across: {xs:?} {ys:?}");
}

#[test]
fn leaf_labels_only_without_multi_level_labels() {
    let mut c = chart(ChartType::Column);
    c.no_multi_level_labels = true;
    // Short leaves, so the row is neither turned nor slanted (D0112's -45 degree slant).
    c.categories = s(&["a", "b", "c", "d", "e", "f", "g", "h"]);
    let img = render(c);
    let (axis, seps) = column_axis(&img);
    assert!(seps.is_empty(), "no separators: {seps:?}");
    // No group labels: the text below the axis is one row of leaves.
    let text = ink_y(&img, (60.0, W), (axis + 1.0, H));
    assert!(text.len() == 1 && text[0].1 - text[0].0 < 60.0, "one row of labels: {text:?}");
}

#[test]
fn horizontal_bars_turn_the_structure() {
    let img = render(chart(ChartType::Bar));
    // The axis line: the tallest column of axis colour; separators run left of it.
    let (axis_col, _) = (0..img.width).map(|x| (x, (0..img.height).filter(|&y| is(&img, x, y, AXIS)).count())).max_by_key(|r| r.1).expect("cols");
    let left = axis_col.saturating_sub(4);
    let seps: Vec<(f64, f64)> = runs((0..img.height).filter(|&y| is(&img, left, y, AXIS)))
        .into_iter()
        .map(|(y0, y1)| {
            let py = ((y0 + y1) / 2.0 * SCALE) as u32;
            let end = (0..=left).rev().take_while(|&x| is(&img, x, py, AXIS)).last().unwrap_or(left);
            ((y0 + y1) / 2.0, f64::from(axis_col - end) / SCALE)
        })
        .collect();
    assert_eq!(seps.len(), 9, "{seps:?}");
    let (ends, mid, leaf) = (seps[0].1, seps[4].1, seps[1].1);
    assert!(leaf + 10.0 < ends && (mid - ends).abs() < 1.5 && (seps[2].1 - leaf) > 10.0, "{seps:?}");
    assert!(seps.iter().all(|s| f64::from(axis_col) / SCALE - s.1 >= -0.5), "nothing left of the chart");
}
