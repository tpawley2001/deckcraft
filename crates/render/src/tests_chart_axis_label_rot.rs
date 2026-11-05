//! Rotated category labels retain their end anchor and all four categories.
use crate::{RenderOpts, render_slide};
use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use std::sync::Arc;
fn image(rotation: f64, bold: bool, only: Option<usize>) -> crate::Image {
    render_slide(&deck(rotation, bold, only), 0, &RenderOpts { scale: 1.0, ..Default::default() })
}
fn deck(rotation: f64, bold: bool, only: Option<usize>) -> Presentation {
    let mut p = Presentation::default();
    let mut c = Chart::sample(ChartType::Column);
    c.title = None;
    c.legend = None;
    c.gridlines = false;
    c.y_hidden = true;
    c.text_size = Some(14.0);
    c.text_color = Some(deckcraft_model::ColorRef::rgb(deckcraft_color::Rgba::BLACK));
    c.cat_label_text.rotation = Some(rotation);
    c.cat_label_text.bold = Some(bold);
    c.cat_label_text.typeface = Some("Liberation Sans".into());
    c.categories = ["Category Alpha", "Category Bravo", "Category Charlie", "Category Delta"]
        .iter()
        .enumerate()
        .map(|(i, s)| if only.is_none_or(|j| i == j) { s.to_string() } else { String::new() })
        .collect();
    c.series.truncate(1);
    c.series[0].values = vec![Some(4.0); 4];
    Arc::make_mut(&mut p.slides[0]).shapes =
        vec![Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(80.0, 50.0, 700.0, 400.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() }];
    p
}
fn pixels(rotation: f64, bold: bool, only: Option<usize>) -> Vec<(u32, u32)> {
    let img = image(rotation, bold, only);
    // The baseline is the long grey horizontal axis; labels start below it.
    let (axis_y, axis_pixels) = (280..440)
        .map(|y| {
            let count = (120..750)
                .filter(|&x| {
                    let p = img.pixel(x, y);
                    p[0] < 240 && p[0].abs_diff(p[1]) < 3 && p[1].abs_diff(p[2]) < 3
                })
                .count();
            (y, count)
        })
        .max_by_key(|&(_, count)| count)
        .unwrap();
    assert!(axis_pixels > 400, "category baseline must be visible between columns: {rotation}, {axis_y}, {axis_pixels}");
    (axis_y + 3..450)
        .flat_map(|y| (80..780).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let p = img.pixel(x, y);
            p[0] < 100 && p[1] < 100 && p[2] < 100
        })
        .collect()
}
#[test]
fn slanted_labels_hang_left_of_their_ticks_without_overlap() {
    let mut all = Vec::new();
    for i in 0..4 {
        let px = pixels(-45.0, false, Some(i));
        assert!(px.len() > 50, "{} dark pixels: {px:?}", px.len());
        let (lo, hi, top, bottom) = (
            px.iter().map(|p| p.0).min().unwrap(),
            px.iter().map(|p| p.0).max().unwrap(),
            px.iter().map(|p| p.1).min().unwrap(),
            px.iter().map(|p| p.1).max().unwrap(),
        );
        let centre = 115.0 + (i as f64 + 0.5) * 159.25;
        assert!(f64::from(bottom - top) >= 0.6 * f64::from(hi - lo), "{lo}..{hi}, {top}..{bottom}");
        assert!((f64::from(hi) - centre).abs() < 0.6 * 159.25 && f64::from(lo) < centre - 20.0);
        assert!(px.iter().all(|p| f64::from(p.0) < centre + 159.25));
        all.push(px);
    }
    for pair in all.windows(2) {
        assert!(!pair[0].iter().any(|p| pair[1].contains(p)));
    }
    let px = pixels(0.0, false, Some(1));
    let w = px.iter().map(|p| p.0).max().unwrap() - px.iter().map(|p| p.0).min().unwrap();
    let h = px.iter().map(|p| p.1).max().unwrap() - px.iter().map(|p| p.1).min().unwrap();
    assert!(w > h * 3);
}
#[test]
fn bold_tick_labels_have_more_ink() {
    for rotation in [0.0, -45.0] {
        let regular = pixels(rotation, false, None).len();
        let bold = pixels(rotation, true, None).len();
        assert!(bold as f64 > regular as f64 * 1.15, "{rotation}: {regular} regular, {bold} bold");
    }
}

#[test]
fn positive_and_vertical_rotations_keep_their_direction() {
    for rotation in [45.0, -90.0] {
        let px = pixels(rotation, false, Some(1));
        assert!(px.len() > 50, "{} dark pixels: {px:?}", px.len());
        let left = px.iter().map(|p| p.0).min().unwrap();
        let right = px.iter().map(|p| p.0).max().unwrap();
        let top = px.iter().map(|p| p.1).min().unwrap();
        let bottom = px.iter().map(|p| p.1).max().unwrap();
        let centre = 354;
        if rotation > 0.0 {
            assert!(left > centre - 20 && right > centre + 30);
        } else {
            assert!(bottom - top > 3 * (right - left));
            assert!(left.abs_diff(centre) < 20);
        }
    }
}
#[test]
fn rotated_labels_shrink_the_automatic_plot() {
    let bar_bottom = |rotation| {
        let img = render_slide(&deck(rotation, false, None), 0, &RenderOpts { scale: 1.0, ..Default::default() });
        (80..450)
            .filter(|&y| {
                let p = img.pixel(347, y);
                u16::from(p[2]) > u16::from(p[0]) + 40
            })
            .max()
            .unwrap()
    };
    assert!(bar_bottom(-45.0) + 30 < bar_bottom(0.0));
}
