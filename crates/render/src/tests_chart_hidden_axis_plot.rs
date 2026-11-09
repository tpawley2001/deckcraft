//! Automatic chart layout: hidden axis labels (`c:tickLblPos val="none"`, `c:delete`) give their room
//! to the plot area. The plot is filled red and its rectangle measured in pixels.
use crate::{RenderOpts, render_slide};
use deckcraft_model::chart::ChartType;
use deckcraft_model::style::Fill;
use deckcraft_model::{Chart, ColorRef, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Plot {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

fn plot(kind: ChartType, cat_hidden: bool, val_hidden: bool) -> Plot {
    let mut p = Presentation::default();
    let mut c = Chart::sample(kind);
    c.title = None;
    c.legend = None;
    c.gridlines = false;
    c.text_size = Some(14.0);
    c.x_hidden = cat_hidden;
    c.y_hidden = val_hidden;
    c.plot_fill = Some(Fill::Solid { color: ColorRef::rgb(deckcraft_color::Rgba::rgb(255, 0, 0)) });
    c.categories = ["North", "South", "East", "West"].iter().map(|s| s.to_string()).collect();
    c.series.truncate(1);
    // Low values so the series leaves the plot fill's corners visible.
    c.series[0].values = vec![Some(1.0), Some(2.0), Some(3.0), Some(10.0)];
    Arc::make_mut(&mut p.slides[0]).shapes =
        vec![Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(80.0, 50.0, 600.0, 400.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() }];
    let img = render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    let (mut l, mut t, mut r, mut b) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for y in 40..470u32 {
        for x in 70..700u32 {
            let px = img.pixel(x, y);
            if px[0] > 220 && px[1] < 40 && px[2] < 40 {
                let (x, y) = (x as i32, y as i32);
                l = l.min(x);
                t = t.min(y);
                r = r.max(x);
                b = b.max(y);
            }
        }
    }
    assert!(l < r && t < b, "{kind:?}: no red plot area found");
    // The plot must stay inside the chart frame with a small inset.
    assert!(l > 80 && t > 50 && r < 680 && b < 450, "{kind:?} cat_hidden={cat_hidden} val_hidden={val_hidden}: {l},{t},{r},{b}");
    Plot { left: l, top: t, right: r, bottom: b }
}

fn near(a: i32, b: i32, what: &str) {
    assert!((a - b).abs() <= 2, "{what}: {a} vs {b}");
}

#[test]
fn column_hidden_category_labels_free_the_bottom_band() {
    let shown = plot(ChartType::Column, false, false);
    let free = plot(ChartType::Column, true, true);
    let cat = plot(ChartType::Column, true, false);
    near(cat.bottom, free.bottom, "column, category labels hidden: bottom = axis-free bottom");
    near(cat.left, shown.left, "column, category labels hidden: value gutter kept");
    near(cat.top, shown.top, "column top");
    assert!(cat.bottom > shown.bottom + 10, "bottom must grow: {cat:?} vs {shown:?}");
}

#[test]
fn column_deleted_value_axis_frees_the_left_gutter() {
    let shown = plot(ChartType::Column, false, false);
    let free = plot(ChartType::Column, true, true);
    let val = plot(ChartType::Column, false, true);
    near(val.left, free.left, "column, value labels hidden: left = axis-free left");
    near(val.bottom, shown.bottom, "column, value labels hidden: category band kept");
}

#[test]
fn bar_hidden_category_labels_free_the_left_gutter() {
    let shown = plot(ChartType::Bar, false, false);
    let free = plot(ChartType::Bar, true, true);
    let cat = plot(ChartType::Bar, true, false);
    near(cat.left, free.left, "bar, category labels hidden: left = axis-free left");
    near(cat.bottom, shown.bottom, "bar, category labels hidden: value band kept");
    assert!(cat.left < shown.left - 10, "left must move: {cat:?} vs {shown:?}");
}

#[test]
fn bar_deleted_value_axis_frees_the_bottom_band() {
    let shown = plot(ChartType::Bar, false, false);
    let free = plot(ChartType::Bar, true, true);
    let val = plot(ChartType::Bar, false, true);
    near(val.bottom, free.bottom, "bar, value labels hidden: bottom = axis-free bottom");
    near(val.left, shown.left, "bar, value labels hidden: category gutter kept");
    assert!(val.bottom > shown.bottom + 10, "bottom must grow: {val:?} vs {shown:?}");
}

#[test]
fn axis_free_plot_is_larger_both_ways() {
    for kind in [ChartType::Column, ChartType::Bar, ChartType::Line] {
        let shown = plot(kind, false, false);
        let free = plot(kind, true, true);
        assert!(free.right - free.left > shown.right - shown.left, "{kind:?} width: {free:?} vs {shown:?}");
        assert!(free.bottom - free.top > shown.bottom - shown.top, "{kind:?} height: {free:?} vs {shown:?}");
    }
}
