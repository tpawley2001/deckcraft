//! Outside-end value labels on a clustered horizontal bar chart start about 0.325 em past the bar's
//! end. Measured from PowerPoint's (Microsoft 365) PDF of three 18 pt Calibri bar charts with
//! `c:showVal` on and no `c:dLblPos`: the first glyph's ink starts 6.7 - 7.0 pt right of the bar's
//! end (a label box ~5.85 pt out plus the digit's side bearing). Columns: the same
//! extra room above the column top (PowerPoint 9.18 - 9.54 pt from column top to digit ink).
use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use std::sync::Arc;

use crate::{RenderOpts, render_slide};

const FRAME: (f64, f64, f64, f64) = (120.0, 110.0, 480.0, 320.0);
const SCALE: f64 = 4.0;

fn chart(kind: ChartType) -> Chart {
    let mut c = Chart::sample(kind);
    let mut s = c.series[0].clone();
    s.name = "Series 1".to_string();
    s.values = vec![Some(1.2), Some(2.3), Some(3.4)];
    s.data_labels = None;
    c.series = vec![s];
    c.categories = vec!["Foo".into(), "Bar".into(), "Baz".into()];
    c.vary_colors = false;
    c.gap_width = 1.5;
    c.overlap = 0.0;
    c.title = None;
    c.legend = None;
    c.text_size = Some(18.0);
    c.chart_text_size = Some(18.0);
    c.gridlines = false;
    c.data_labels = true;
    c
}

fn render(c: Chart) -> crate::raster::Image {
    let mut p = Presentation::default();
    for m in &mut p.masters {
        let fonts = &mut Arc::make_mut(m).theme.fonts;
        fonts.minor.latin = "Calibri".into();
        fonts.major.latin = "Calibri".into();
    }
    let (x, y, w, h) = FRAME;
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(x, y, w, h)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    render_slide(&p, 0, &RenderOpts { scale: SCALE, ..Default::default() })
}

fn coloured([r, g, b, _]: [u8; 4]) -> bool {
    r.max(g).max(b) - r.min(g).min(b) > 60
}

fn dark([r, g, b, _]: [u8; 4]) -> bool {
    r.max(g).max(b) < 130
}

/// For each horizontal bar: the smallest gap (pt) between its right end and the first dark pixel
/// to its right on the same row.
fn bar_label_gaps(img: &crate::raster::Image) -> Vec<f64> {
    let (x, y, w, h) = FRAME;
    let (x0, x1) = ((x * SCALE) as u32, ((x + w) * SCALE) as u32 - 1);
    let mut bars: Vec<(u32, f64)> = vec![]; // (bar end px, min gap pt)
    for py in (y * SCALE) as u32..((y + h) * SCALE) as u32 {
        let mut px = x0;
        while px < x1 {
            if !coloured(img.pixel(px, py)) {
                px += 1;
                continue;
            }
            let start = px;
            while px < x1 && coloured(img.pixel(px, py)) {
                px += 1;
            }
            if px - start < 40 {
                continue;
            }
            let end = px - 1;
            if let Some(t) = (px..x1.min(px + 200)).find(|&q| dark(img.pixel(q, py))) {
                let gap = (t - end) as f64 / SCALE;
                match bars.iter_mut().find(|b| b.0.abs_diff(end) <= 2) {
                    Some(b) => b.1 = b.1.min(gap),
                    None => bars.push((end, gap)),
                }
            }
        }
    }
    bars.into_iter().map(|b| b.1).collect()
}

#[test]
fn clustered_bar_value_labels_sit_powerpoints_gap_past_the_bar_end() {
    let gaps = bar_label_gaps(&render(chart(ChartType::Bar)));
    assert_eq!(gaps.len(), 3, "one label per bar: {gaps:?}");
    for g in gaps {
        assert!((6.0..=7.9).contains(&g), "label ink starts {g:.2} pt past the bar end, PowerPoint 6.7 - 7.0 pt");
    }
}

/// Columns: PowerPoint's label ink (digits sit on the baseline) starts 9.18 - 9.54 pt above the
/// column top on the same 18 pt chart (ours was 5.22 pt).
#[test]
fn column_value_labels_sit_powerpoints_gap_above_the_column() {
    let img = render(chart(ChartType::Column));
    let (x, y, w, h) = FRAME;
    let mut gaps: Vec<(u32, f64)> = vec![]; // (column top px, min gap pt)
    for px in (x * SCALE) as u32..((x + w) * SCALE) as u32 {
        let col: Vec<u32> = ((y * SCALE) as u32..((y + h) * SCALE) as u32).filter(|&py| coloured(img.pixel(px, py))).collect();
        if col.len() < 40 {
            continue;
        }
        let top = col[0];
        if let Some(t) = (top.saturating_sub(160)..top).rev().find(|&py| dark(img.pixel(px, py))) {
            let gap = (top - t) as f64 / SCALE;
            match gaps.iter_mut().find(|g| g.0.abs_diff(top) <= 2) {
                Some(g) => g.1 = g.1.min(gap),
                None => gaps.push((top, gap)),
            }
        }
    }
    assert_eq!(gaps.len(), 3, "one label per column: {gaps:?}");
    for (_, g) in gaps {
        assert!((8.6..=10.1).contains(&g), "label ink starts {g:.2} pt above the column top, PowerPoint 9.18 - 9.54 pt");
    }
}
