//! A bubble chart draws one filled circle per point, area-proportional to its bubble size, and no
//! connecting line. Measured on PowerPoint's PDF (bubbleScale 100, sizes 10 / 8 / 4): diameters 63.8 /
//! 57.0 / 39.8 pt, i.e. d = 0.278 x min(plot width, plot height) x sqrt(size / max size).

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, Series};
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

const SCALE: f64 = 2.0;
const BLUE: Rgba = Rgba { r: 0x30, g: 0x50, b: 0xC0, a: 255 };

fn chart() -> Chart {
    let mut c = Chart::sample(ChartType::Bubble);
    c.title = None;
    c.legend = None;
    c.gridlines = true;
    c.y_min = Some(0.0);
    c.y_max = Some(4.0);
    c.series = vec![Series {
        name: "S".into(),
        x_values: vec![Some(1.0), Some(2.0), Some(3.0)],
        values: vec![Some(2.0), Some(2.0), Some(2.0)],
        sizes: vec![Some(10.0), Some(4.0), Some(8.0)],
        fill: Some(Fill::solid(ColorRef::rgb(BLUE))),
        line: Some(Line::solid(ColorRef::rgb(BLUE), 2.0)),
        ..Default::default()
    }];
    c
}

fn render(c: Chart) -> Image {
    let sh = Shape { id: ShapeId(7), xfrm: Some(Xfrm::new(0.0, 0.0, 600.0, 400.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    let mut p = Presentation::default();
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn is_blue(p: [u8; 4]) -> bool {
    p[0].abs_diff(BLUE.r) <= 24 && p[1].abs_diff(BLUE.g) <= 24 && p[2].abs_diff(BLUE.b) <= 24
}

/// Diameters in points of the blue blobs, left to right (columns grouped where blue runs are contiguous),
/// from each blob's area.
fn diameters(img: &Image) -> Vec<f64> {
    let per_col: Vec<usize> = (0..img.width).map(|x| (0..img.height).filter(|&y| is_blue(img.pixel(x, y))).count()).collect();
    let mut blobs = vec![];
    let mut area = 0usize;
    for n in per_col.iter().copied().chain([0]) {
        if n > 0 {
            area += n;
        } else if area > 0 {
            blobs.push(2.0 * (area as f64 / std::f64::consts::PI).sqrt() / SCALE);
            area = 0;
        }
    }
    blobs
}

/// The plot's height in points: from the top-most to the bottom-most horizontal gridline/axis row.
fn plot_height(img: &Image) -> f64 {
    let grey = |p: [u8; 4]| p[0] < 235 && p[0].abs_diff(p[1]) < 8 && p[1].abs_diff(p[2]) < 8;
    let rows: Vec<u32> = (0..img.height).filter(|&y| (0..img.width).filter(|&x| grey(img.pixel(x, y))).count() as u32 > img.width / 2).collect();
    assert!(rows.len() >= 2, "no gridlines found");
    f64::from(rows[rows.len() - 1] - rows[0]) / SCALE
}

#[test]
fn bubbles_are_area_proportional_circles() {
    let img = render(chart());
    let d = diameters(&img);
    assert_eq!(d.len(), 3, "three separate bubbles, no connecting line: {d:?}");
    let (big, small, mid) = (d[0], d[1], d[2]);
    assert!((small / big - 0.632).abs() <= 0.04, "size 4 / size 10 diameter {} (PowerPoint 0.624)", small / big);
    assert!((mid / big - 0.894).abs() <= 0.04, "size 8 / size 10 diameter {} (PowerPoint 0.893)", mid / big);
}

#[test]
fn largest_bubble_is_0_278_of_the_plot() {
    let img = render(chart());
    let d = diameters(&img);
    let h = plot_height(&img);
    let r = d.iter().copied().fold(0.0, f64::max) / h;
    assert!((0.25..=0.31).contains(&r), "largest bubble {r} of the plot height, PowerPoint 0.278");
}
