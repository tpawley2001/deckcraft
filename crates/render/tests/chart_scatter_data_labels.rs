//! Scatter and bubble series draw their data labels (`c:dLbls`), placed by `c:dLblPos`
//! (ECMA-376 Part 1 §21.2.2.48) with per-point `c:dLbl` overrides (§21.2.2.47). Placement measured
//! from PowerPoint's PDF export of a scatter chart with 18 pt labels: right = the label box starts
//! 11 pt right of the marker centre, vertically centred; bottom = the box top 11.5 pt below the
//! centre, horizontally centred; centre = centred on the marker. No position = right.
//!
//! Each test renders the chart with labels on and off; the pixels that differ are label ink,
//! assigned to the nearest marker.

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

fn pt(v: f64) -> f64 {
    v * SCALE
}

fn has_ink(i: &Ink) -> (f64, f64, f64, f64) {
    let (x0, y0, x1, y1, n) = i.expect("a label next to the marker");
    assert!(n >= 10, "only {n} ink pixels");
    (x0, y0, x1, y1)
}

fn assert_right(c: (f64, f64), i: &Ink) {
    let (x0, y0, _, y1) = has_ink(i);
    assert!(x0 >= c.0 + pt(8.0) && x0 <= c.0 + pt(16.0), "right: ink starts {:.1} pt from the centre", (x0 - c.0) / SCALE);
    assert!(((y0 + y1) / 2.0 - c.1).abs() <= pt(4.0), "right: vertically centred, off by {:.1} pt", ((y0 + y1) / 2.0 - c.1) / SCALE);
}

fn assert_bottom(c: (f64, f64), i: &Ink) {
    let (x0, y0, x1, _) = has_ink(i);
    assert!(y0 >= c.1 + pt(8.0) && y0 <= c.1 + pt(18.0), "bottom: ink top {:.1} pt below the centre", (y0 - c.1) / SCALE);
    assert!(((x0 + x1) / 2.0 - c.0).abs() <= pt(4.0), "bottom: horizontally centred, off by {:.1} pt", ((x0 + x1) / 2.0 - c.0) / SCALE);
}

fn assert_centre(c: (f64, f64), i: &Ink) {
    let (x0, y0, x1, y1) = has_ink(i);
    assert!(((x0 + x1) / 2.0 - c.0).abs() <= pt(3.0), "centre: x off by {:.1} pt", ((x0 + x1) / 2.0 - c.0) / SCALE);
    assert!(((y0 + y1) / 2.0 - c.1).abs() <= pt(4.0), "centre: y off by {:.1} pt", ((y0 + y1) / 2.0 - c.1) / SCALE);
}

#[test]
fn scatter_labels_default_to_the_right_of_each_marker() {
    let (ctr, ink) = label_ink(&chart(ChartType::Scatter, true, None, Vec::new()));
    for (c, i) in ctr.iter().zip(&ink) {
        assert_right(*c, i);
    }
}

#[test]
fn scatter_labels_left_and_top() {
    let (ctr, ink) = label_ink(&chart(ChartType::Scatter, true, Some(LabelPos::Left), Vec::new()));
    for (c, i) in ctr.iter().zip(&ink) {
        let (_, y0, x1, y1) = has_ink(i);
        assert!(x1 <= c.0 - pt(8.0) && x1 >= c.0 - pt(18.0), "left: ink ends {:.1} pt from the centre", (c.0 - x1) / SCALE);
        assert!(((y0 + y1) / 2.0 - c.1).abs() <= pt(4.0), "left: vertically centred");
    }
    let (ctr, ink) = label_ink(&chart(ChartType::Scatter, true, Some(LabelPos::Top), Vec::new()));
    for (c, i) in ctr.iter().zip(&ink) {
        let (x0, _, x1, y1) = has_ink(i);
        assert!(y1 <= c.1 - pt(7.0) && y1 >= c.1 - pt(20.0), "top: ink bottom {:.1} pt above the centre", (c.1 - y1) / SCALE);
        assert!(((x0 + x1) / 2.0 - c.0).abs() <= pt(4.0), "top: horizontally centred");
    }
}

#[test]
fn scatter_labels_bottom_and_centre() {
    let (ctr, ink) = label_ink(&chart(ChartType::Scatter, true, Some(LabelPos::Bottom), Vec::new()));
    for (c, i) in ctr.iter().zip(&ink) {
        assert_bottom(*c, i);
    }
    let (ctr, ink) = label_ink(&chart(ChartType::Scatter, true, Some(LabelPos::Center), Vec::new()));
    for (c, i) in ctr.iter().zip(&ink) {
        assert_centre(*c, i);
    }
}

#[test]
fn a_point_override_moves_or_deletes_one_label() {
    let points = vec![
        (0, PointLabel { pos: Some(LabelPos::Bottom), deleted: false, ..Default::default() }),
        (2, PointLabel { pos: None, deleted: true, ..Default::default() }),
    ];
    let (ctr, ink) = label_ink(&chart(ChartType::Scatter, true, Some(LabelPos::Right), points));
    assert_bottom(ctr[0], &ink[0]);
    assert_right(ctr[1], &ink[1]);
    assert!(ink[2].is_none_or(|i| i.4 < 5), "a deleted point label draws nothing: {:?}", ink[2]);
}

#[test]
fn bubble_labels_can_sit_in_the_bubble_centre() {
    let (ctr, ink) = label_ink(&chart(ChartType::Bubble, true, Some(LabelPos::Center), Vec::new()));
    for (c, i) in ctr.iter().zip(&ink) {
        assert_centre(*c, i);
    }
}

#[test]
fn labels_off_draws_no_label_ink() {
    let mut c = chart(ChartType::Scatter, false, None, Vec::new());
    c.data_labels = false;
    let (_, ink) = label_ink(&c);
    assert!(ink.iter().all(|i| i.is_none()), "{ink:?}");
}
