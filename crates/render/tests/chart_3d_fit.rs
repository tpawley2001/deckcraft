//! A 3-D column chart with series in rows fits its 3-D box into the chart the way PowerPoint does
//! (front columns as wide and placed as PowerPoint draws them) and draws the box's axis lines.
//! Expected values were measured from PowerPoint's own render of the same chart; see the task spec.
//! NOTE FOR THE IMPLEMENTER: this file was not compile-checked when written; fixing a compile error in
//! its helper code is fine, never its assertions or measured numbers.

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, Series, View3d};
use deckcraft_model::style::{ColorRef, Fill};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

const FILLS: [Rgba; 3] =
    [Rgba { r: 0x4F, g: 0x81, b: 0xBD, a: 255 }, Rgba { r: 0xC0, g: 0x50, b: 0x4D, a: 255 }, Rgba { r: 0x9B, g: 0xBB, b: 0x59, a: 255 }];

fn chart() -> Chart {
    let mut c = Chart::sample(ChartType::Column);
    c.title = None;
    // The reference deck's c:bar3DChart has no c:gapWidth, so ECMA-376 §21.2.2.75's default (150%)
    // applies; `Chart::sample` carries PowerPoint's new-chart 219%.
    c.gap_width = 1.5;
    c.legend = Some("r".into());
    c.gridlines = true;
    c.y_hidden = false;
    c.text_size = Some(18.0);
    c.y_min = None;
    c.y_max = None;
    c.categories = (1..=4).map(|i| format!("Category {i}")).collect();
    let values = [[4.3, 2.5, 3.5, 4.5], [2.4, 4.4, 1.8, 2.8], [2.0, 2.0, 3.0, 5.0]];
    c.series = values
        .iter()
        .enumerate()
        .map(|(i, v)| Series {
            name: format!("Series {}", i + 1),
            values: v.iter().map(|x| Some(*x)).collect(),
            fill: Some(Fill::solid(ColorRef::rgb(FILLS[i]))),
            ..Default::default()
        })
        .collect();
    c.view3d = Some(View3d { perspective: 30.0, series_rows: true, ..Default::default() });
    c
}

/// The chart in PowerPoint's frame: (36, 126) pt, 648 x 356.4 pt, drawn at 1 px per pt.
fn render() -> Image {
    let sh =
        Shape { id: ShapeId(7), xfrm: Some(Xfrm::new(36.0, 126.0, 648.0, 356.4)), kind: ShapeKind::Chart(Box::new(chart())), ..Default::default() };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() })
}

/// Series 1's blue (front and shaded side faces).
fn bluish(p: [u8; 4]) -> bool {
    let (r, g, b) = (i32::from(p[0]), i32::from(p[1]), i32::from(p[2]));
    b > r + 50 && b > g + 25
}

/// Spans [x0, x1] of bluish pixels along row `y`, joining gaps of up to 3 px.
fn blue_runs(img: &Image, y: u32) -> Vec<(u32, u32)> {
    let mut runs: Vec<(u32, u32)> = vec![];
    for x in 0..img.width.min(560) {
        if bluish(img.pixel(x, y)) {
            match runs.last_mut() {
                Some(r) if x <= r.1 + 4 => r.1 = x,
                _ => runs.push((x, x)),
            }
        }
    }
    runs.retain(|r| r.1 - r.0 >= 4);
    runs
}

/// An axis-line grey pixel (about RGB 133,135,133; anti-aliasing allowed) within `r` px of (x, y).
fn grey_near(img: &Image, x: f64, y: f64, r: i64) -> bool {
    let (cx, cy) = (x.round() as i64, y.round() as i64);
    (-r..=r).any(|dy| {
        (-r..=r).any(|dx| {
            let (px, py) = (cx + dx, cy + dy);
            if px < 0 || py < 0 || px >= i64::from(img.width) || py >= i64::from(img.height) {
                return false;
            }
            let p = img.pixel(px as u32, py as u32);
            let (lo, hi) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
            lo >= 90 && hi <= 185 && hi - lo <= 14
        })
    })
}

#[test]
fn front_columns_are_as_wide_and_placed_as_powerpoints() {
    let img = render();
    let runs = blue_runs(&img, 338);
    // PowerPoint, front + side face of each Series 1 column at y = 338 pt.
    let expected = [(121.5, 170.2), (206.2, 255.0), (296.2, 344.2), (391.5, 439.5)];
    assert_eq!(runs.len(), 4, "four front columns: {runs:?}");
    for ((x0, x1), (e0, e1)) in runs.iter().zip(expected) {
        let (x0, x1) = (f64::from(*x0), f64::from(*x1));
        assert!((x0 - e0).abs() <= 6.0, "column starts at {x0}, PowerPoint {e0}: {runs:?}");
        assert!(((x1 - x0) - (e1 - e0)).abs() <= 5.0, "column span {} pt, PowerPoint {} pt: {runs:?}", x1 - x0, e1 - e0);
    }
}

#[test]
fn the_box_axes_are_drawn_as_lines() {
    let img = render();
    // Midpoints of PowerPoint's axis lines (category: front floor edge; value: front-left edge;
    // series: right floor edge going back).
    let cat = ((84.3 + 452.3) / 2.0, (377.9 + 425.4) / 2.0);
    let val = ((84.3 + 75.0) / 2.0, (377.8 + 194.1) / 2.0);
    let ser = ((452.3 + 512.5) / 2.0, (425.4 + 337.6) / 2.0);
    for (name, (x, y)) in [("category", cat), ("value", val), ("series", ser)] {
        assert!(grey_near(&img, x, y, 4), "{name} axis line near ({x:.1}, {y:.1})");
    }
}
