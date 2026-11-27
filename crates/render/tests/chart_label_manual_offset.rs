//! A data label moved by hand (`c:dLbl/c:layout/c:manualLayout`, ECMA-376 Part 1 §21.2.2.95, factor
//! mode) sits at its automatic position plus (x * frame width, y * frame height). Measured on
//! PowerPoint's PDF of a scatter chart: x = -0.075 moves the label 0.075 of the frame width left.
//!
//! Harness as in chart_scatter_data_labels.rs: labels on minus labels off = label ink, assigned
//! to the nearest marker. Frame 600 x 400 pt, drawn at 2 px/pt.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, LabelPos, PointLabel, Series};
use deckcraft_model::style::{ColorRef, Fill, Line};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{Image, RenderOpts, render_slide};

const SCALE: f64 = 2.0;

fn chart(kind: ChartType, labels: bool, pos: Option<LabelPos>, points: Vec<(usize, PointLabel)>) -> Chart {
    let mut c = Chart::sample(kind);
    c.title = None;
    c.legend = None;
    c.vary_colors = false;
    c.text_size = Some(18.0);
    c.text_color = Some(ColorRef::rgb(Rgba::rgb(0, 0, 0)));
    c.gridlines = false;
    let blue = Fill::solid(ColorRef::rgb(Rgba::rgb(0, 0, 255)));
    let bubble = kind == ChartType::Bubble;
    c.series = vec![Series {
        name: "S".into(),
        x_values: [1.0, 2.0, 3.0].map(Some).to_vec(),
        values: [1.0, 3.0, 2.0].map(Some).to_vec(),
        sizes: if bubble { [1.0, 1.0, 1.0].map(Some).to_vec() } else { Vec::new() },
        fill: bubble.then(|| blue.clone()),
        line: Some(Line { fill: Some(Fill::None), ..Default::default() }),
        marker: (!bubble).then(|| "circle".to_string()),
        marker_size: (!bubble).then_some(7.0),
        marker_fill: (!bubble).then(|| blue.clone()),
        marker_line: (!bubble).then(|| Line { fill: Some(Fill::None), ..Default::default() }),
        data_labels: Some(labels),
        label_pos: pos,
        point_labels: points,
        ..Default::default()
    }];
    c
}

fn render(c: &Chart) -> Image {
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes = vec![Shape {
        id: ShapeId(900),
        xfrm: Some(Xfrm::new(60.0, 60.0, 600.0, 400.0)),
        kind: ShapeKind::Chart(Box::new(c.clone())),
        ..Default::default()
    }];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn blue(px: [u8; 4]) -> bool {
    px[2] > 180 && px[0] < 90 && px[1] < 90
}

/// Marker (or bubble) centres in pixels, left to right: the blue blobs of the labels-off render.
fn centres(img: &Image) -> Vec<(f64, f64)> {
    let mut pts = Vec::new();
    for y in 0..img.height {
        for x in 0..img.width {
            if blue(img.pixel(x, y)) {
                pts.push((x as f64, y as f64));
            }
        }
    }
    pts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut groups: Vec<Vec<(f64, f64)>> = Vec::new();
    for p in pts {
        match groups.last_mut() {
            Some(g) if p.0 - g.last().map_or(p.0, |q| q.0) <= 4.0 => g.push(p),
            _ => groups.push(vec![p]),
        }
    }
    let out: Vec<(f64, f64)> =
        groups.iter().map(|g| (g.iter().map(|p| p.0).sum::<f64>() / g.len() as f64, g.iter().map(|p| p.1).sum::<f64>() / g.len() as f64)).collect();
    assert_eq!(out.len(), 3, "three markers expected, found {}", out.len());
    out
}

/// Ink bounding box (x0, y0, x1, y1, pixel count) per marker, in pixels; None: no ink near it.
type Ink = Option<(f64, f64, f64, f64, usize)>;

fn label_ink(c: &Chart) -> (Vec<(f64, f64)>, Vec<Ink>) {
    let mut off = c.clone();
    off.series[0].data_labels = Some(false);
    let (a, b) = (render(&off), render(c));
    let ctr = centres(&a);
    let mut ink: Vec<Ink> = vec![None; ctr.len()];
    let reach = 50.0 * SCALE;
    for y in 0..b.height {
        for x in 0..b.width {
            let (p, q) = (a.pixel(x, y), b.pixel(x, y));
            let differs = (0..3).any(|k| p[k].abs_diff(q[k]) > 60);
            let dark = (q[0] as u32 + q[1] as u32 + q[2] as u32) < 300;
            if !(differs && dark) {
                continue;
            }
            let (fx, fy) = (x as f64, y as f64);
            let (k, d) = ctr
                .iter()
                .enumerate()
                .map(|(k, c)| (k, ((c.0 - fx).powi(2) + (c.1 - fy).powi(2)).sqrt()))
                .min_by(|l, r| l.1.total_cmp(&r.1))
                .expect("markers");
            if d > reach {
                continue;
            }
            ink[k] = Some(match ink[k] {
                None => (fx, fy, fx, fy, 1),
                Some((x0, y0, x1, y1, n)) => (x0.min(fx), y0.min(fy), x1.max(fx), y1.max(fy), n + 1),
            });
        }
    }
    (ctr, ink)
}

fn moved(offset: [f64; 2]) -> Vec<(usize, PointLabel)> {
    vec![(1, PointLabel { offset: Some(offset), ..Default::default() })]
}

fn ink_box(i: &Ink) -> (f64, f64, f64, f64) {
    let (x0, y0, x1, y1, n) = i.expect("a label next to the marker");
    assert!(n >= 10, "only {n} ink pixels");
    (x0, y0, x1, y1)
}

#[test]
fn a_horizontal_offset_moves_the_label_by_a_fraction_of_the_frame_width() {
    let (_, base) = label_ink(&chart(ChartType::Scatter, true, Some(LabelPos::Right), Vec::new()));
    let (_, ink) = label_ink(&chart(ChartType::Scatter, true, Some(LabelPos::Right), moved([-0.075, 0.0])));
    let (b, m) = (ink_box(&base[1]), ink_box(&ink[1]));
    // -0.075 * 600 pt * 2 px/pt = -90 px.
    assert!((m.0 - b.0 + 90.0).abs() <= 3.0, "label left edge moved {:.1} px, want -90", m.0 - b.0);
    assert!((m.1 - b.1).abs() <= 2.0, "no vertical move: {:.1} px", m.1 - b.1);
    // The other labels stay put.
    for k in [0, 2] {
        let (bb, mm) = (ink_box(&base[k]), ink_box(&ink[k]));
        assert!((bb.0 - mm.0).abs() <= 1.0 && (bb.1 - mm.1).abs() <= 1.0, "label {k} moved");
    }
}

#[test]
fn a_vertical_offset_moves_the_label_by_a_fraction_of_the_frame_height() {
    let (_, base) = label_ink(&chart(ChartType::Scatter, true, Some(LabelPos::Right), Vec::new()));
    let (_, ink) = label_ink(&chart(ChartType::Scatter, true, Some(LabelPos::Right), moved([0.0, 0.05])));
    let (b, m) = (ink_box(&base[1]), ink_box(&ink[1]));
    // 0.05 * 400 pt * 2 px/pt = 40 px down.
    assert!((m.1 - b.1 - 40.0).abs() <= 3.0, "label top moved {:.1} px, want +40", m.1 - b.1);
    assert!((m.0 - b.0).abs() <= 2.0, "no horizontal move: {:.1} px", m.0 - b.0);
}

#[test]
fn the_offset_applies_on_top_of_a_point_position() {
    let points = vec![(1, PointLabel { pos: Some(LabelPos::Bottom), offset: Some([0.05, 0.0]), ..Default::default() })];
    let (_, base) = label_ink(&chart(
        ChartType::Scatter,
        true,
        Some(LabelPos::Right),
        vec![(1, PointLabel { pos: Some(LabelPos::Bottom), ..Default::default() })],
    ));
    let (_, ink) = label_ink(&chart(ChartType::Scatter, true, Some(LabelPos::Right), points));
    let (b, m) = (ink_box(&base[1]), ink_box(&ink[1]));
    // 0.05 * 600 * 2 = 60 px right of the bottom placement.
    assert!((m.0 - b.0 - 60.0).abs() <= 3.0, "moved {:.1} px, want +60", m.0 - b.0);
}

#[test]
fn no_offset_draws_as_before() {
    // Guard.
    let (_, a) = label_ink(&chart(ChartType::Scatter, true, Some(LabelPos::Right), Vec::new()));
    let (_, b) = label_ink(&chart(ChartType::Scatter, true, Some(LabelPos::Right), vec![(1, PointLabel::default())]));
    assert_eq!(ink_box(&a[1]), ink_box(&b[1]));
}
