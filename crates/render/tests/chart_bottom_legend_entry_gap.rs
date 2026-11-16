//! A bottom legend (`c:legendPos val="b"`) leaves PowerPoint's space between one entry's text and the
//! next entry's key. Expected key pitches were measured on PowerPoint's own PDF export of column/area
//! charts with Calibri 11.97 pt legend text and entries "Series 1", "Series 2", ...: two entries on a
//! 432 x 252 pt frame step 57.72 pt key to key, three entries on a 640 x 427 pt frame step 58.57 pt.
//! Every gap in one row is the same.

use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};
use std::sync::Arc;

const SCALE: f64 = 4.0;
const X0: f64 = 20.0;
const Y0: f64 = 20.0;
const TEXT: f64 = 11.97;

fn deck(n: usize, w: f64, h: f64) -> Presentation {
    let mut c = Chart::sample(ChartType::Column);
    c.categories = (1..=4).map(|i| format!("Category {i}")).collect();
    c.series.truncate(n);
    assert_eq!(c.series.len(), n, "sample chart has {n} series");
    for (i, s) in c.series.iter_mut().enumerate() {
        s.name = format!("Series {}", i + 1);
    }
    c.title = None;
    c.legend = Some("b".to_string());
    c.text_size = Some(TEXT);
    let mut p = Presentation::default();
    for m in &mut p.masters {
        Arc::make_mut(m).theme.fonts.minor.latin = "Calibri".to_string();
    }
    Arc::make_mut(&mut p.slides[0]).shapes =
        vec![Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(X0, Y0, w, h)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() }];
    p
}

/// Left edges (pt) of the legend keys: the coloured squares in the lowest row of coloured pixels
/// inside the frame (the legend sits below the plot; axis labels and legend text are grey).
fn key_lefts(n: usize, w: f64, h: f64) -> Vec<f64> {
    let img = render_slide(&deck(n, w, h), 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let px = |v: f64| (v * SCALE) as u32;
    let (x0, x1) = (px(X0), px(X0 + w).min(img.width - 1));
    let (y0, y1) = (px(Y0), px(Y0 + h).min(img.height - 1));
    let sat = |x: u32, y: u32| {
        let p = img.pixel(x, y);
        let (mx, mn) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
        mx - mn > 60
    };
    let bottom = (y0..y1).rev().find(|&y| (x0..x1).any(|x| sat(x, y))).expect("legend keys");
    // A row a few pixels above the keys' bottom edge, inside every key.
    let y = bottom - 4;
    let mut lefts = Vec::new();
    let mut inside = false;
    for x in x0..x1 {
        let s = sat(x, y);
        if s && !inside {
            lefts.push(f64::from(x) / SCALE);
        }
        inside = s;
    }
    assert_eq!(lefts.len(), n, "expected {n} legend keys in one row, found {lefts:?}");
    lefts
}

fn pitches(n: usize, w: f64, h: f64) -> Vec<f64> {
    let l = key_lefts(n, w, h);
    l.windows(2).map(|p| p[1] - p[0]).collect()
}

#[test]
fn two_entries_pitch() {
    let p = pitches(2, 432.0, 252.0);
    assert!((p[0] - 57.72).abs() <= 0.6, "key pitch {p:?} pt, PowerPoint 57.72 pt");
}

#[test]
fn three_entries_pitch() {
    let p = pitches(3, 640.0, 427.0);
    for v in &p {
        assert!((v - 58.57).abs() <= 0.6, "key pitch {p:?} pt, PowerPoint 58.57 pt");
    }
}

#[test]
fn gaps_in_one_row_are_equal() {
    let p = pitches(3, 640.0, 427.0);
    assert!((p[0] - p[1]).abs() <= 0.3, "uneven pitches {p:?}");
}
