//! Category labels with no angle in the file slant to -45 degrees when they don't fit their band.
use crate::{RenderOpts, render_slide};
use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use std::sync::Arc;

const SIZE: f64 = 18.0;

fn image(kind: ChartType, width: f64, rotation: Option<f64>, only: Option<usize>) -> crate::Image {
    render_slide(&deck(kind, width, rotation, only), 0, &RenderOpts { scale: 1.0, ..Default::default() })
}

fn deck(kind: ChartType, width: f64, rotation: Option<f64>, only: Option<usize>) -> Presentation {
    let mut p = Presentation::default();
    let mut c = Chart::sample(kind);
    c.title = None;
    c.legend = None;
    c.gridlines = false;
    c.y_hidden = true;
    c.text_size = Some(SIZE);
    c.text_color = Some(deckcraft_model::ColorRef::rgb(deckcraft_color::Rgba::BLACK));
    c.cat_label_text.rotation = rotation;
    c.cat_label_text.typeface = Some("Liberation Sans".into());
    c.categories = (1..=4).map(|i| if only.is_none_or(|j| j + 1 == i) { format!("Category {i}") } else { String::new() }).collect();
    c.series.truncate(1);
    c.series[0].values = vec![Some(4.0); 4];
    Arc::make_mut(&mut p.slides[0]).shapes =
        vec![Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(80.0, 50.0, width, 320.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() }];
    p
}

/// The category axis line: its row and its first and last columns.
fn axis(img: &crate::Image) -> (u32, u32, u32) {
    let grey = |x: u32, y: u32| {
        let p = img.pixel(x, y);
        p[0] < 240 && p[0] > 100 && p[0].abs_diff(p[1]) < 3 && p[1].abs_diff(p[2]) < 3
    };
    let (y, _) = (100..370).map(|y| (y, (80..760).filter(|&x| grey(x, y)).count())).max_by_key(|&(_, n)| n).unwrap();
    let xs: Vec<u32> = (80..760).filter(|&x| grey(x, y)).collect();
    (y, xs[0], xs[xs.len() - 1])
}

/// The dark label pixels below the axis line.
fn ink(img: &crate::Image, axis_y: u32) -> Vec<(u32, u32)> {
    (axis_y + 2..372)
        .flat_map(|y| (60..780).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let p = img.pixel(x, y);
            p[0] < 100 && p[1] < 100 && p[2] < 100
        })
        .collect()
}

fn height(px: &[(u32, u32)]) -> f64 {
    f64::from(px.iter().map(|p| p.1).max().unwrap() - px.iter().map(|p| p.1).min().unwrap())
}

#[test]
fn narrow_band_labels_slant_like_an_explicit_minus_45() {
    let auto = image(ChartType::Column, 240.0, None, None);
    let explicit = image(ChartType::Column, 240.0, Some(-45.0), None);
    assert!(auto.pixels == explicit.pixels, "automatic slant must draw as the explicit -45 degree angle");
    let (axis_y, x0, x1) = axis(&auto);
    let band = f64::from(x1 - x0) / 4.0;
    for i in 0..4 {
        let px = ink(&image(ChartType::Column, 240.0, None, Some(i)), axis_y);
        assert!(px.len() > 50, "label {i}: {} dark pixels", px.len());
        assert!(height(&px) > 1.5 * SIZE * 1.2, "label {i} is not slanted: {} rows", height(&px));
        let right = f64::from(px.iter().map(|p| p.0).max().unwrap());
        let centre = f64::from(x0) + band * (i as f64 + 0.5);
        assert!((right - centre).abs() < SIZE * 0.8, "label {i} ends at {right}, band centre {centre}");
    }
}

#[test]
fn labels_that_fit_stay_on_one_horizontal_line() {
    let img = image(ChartType::Column, 460.0, None, None);
    let (axis_y, x0, x1) = axis(&img);
    let one = ink(&image(ChartType::Column, 460.0, None, Some(1)), axis_y);
    let width = one.iter().map(|p| p.0).max().unwrap() - one.iter().map(|p| p.0).min().unwrap();
    assert!(f64::from(x1 - x0) / 4.0 > f64::from(width) + 2.0, "band must fit the label");
    let px = ink(&img, axis_y);
    assert!(px.len() > 200);
    assert!(height(&px) < 1.6 * SIZE, "{} rows", height(&px));
}

#[test]
fn explicit_horizontal_angle_is_never_slanted() {
    let img = image(ChartType::Column, 240.0, Some(0.0), Some(1));
    let (axis_y, _, _) = axis(&img);
    let px = ink(&img, axis_y);
    assert!(px.len() > 50);
    assert!(height(&px) < 2.0 * SIZE * 1.2, "{} rows", height(&px));
}

#[test]
fn horizontal_bar_charts_are_unaffected() {
    let auto = image(ChartType::Bar, 240.0, None, None);
    let explicit = image(ChartType::Bar, 240.0, Some(0.0), None);
    assert!(auto.pixels == explicit.pixels);
}
