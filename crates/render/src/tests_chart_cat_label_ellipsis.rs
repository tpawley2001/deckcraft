//! Automatic (slanted) category labels that would take too much of the chart are cut with an
//! ellipsis, so the plot keeps its height. Measured on PowerPoint's PDF export of two decks:
//!
//! | chart (frame, pt)         | labels                     | PP plot height | PP label text |
//! |---------------------------|----------------------------|----------------|---------------|
//! | A 210.45 x 143.26, title 18.62, legend b, Arial 11.97 | "Категория 1..4" | 39.0 | "Кат…"     |
//! | B 149.28 x 108.97, no title/legend, cat Calibri 10, val 18 | "Category 1..4" | 49.4 | "Categor…" |
//!
//! In both PowerPoint slants the labels to -45 degrees and the slanted labels' ink spans about 31 %
//! of the plot-plus-labels height (A 20.75 of 66.75 pt, B 26.0 of 83.2 pt).
use std::sync::Arc;

use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};

use crate::place_slide;

fn chart_a() -> (Chart, f64, f64) {
    let mut c = Chart::sample(ChartType::Column);
    c.title = Some("Chart Title".into());
    c.title_size = Some(18.62);
    c.title_bold = Some(false);
    c.legend = Some("b".into());
    c.legend_text_size = Some(11.97);
    c.text_size = Some(11.97);
    c.gridlines = true;
    c.categories = (1..=4).map(|i| format!("Категория {i}")).collect();
    for t in [&mut c.cat_label_text, &mut c.val_label_text] {
        t.typeface = Some("Arial".into());
        t.size = Some(11.97);
    }
    (c, 210.45, 143.26)
}

fn chart_b() -> (Chart, f64, f64) {
    let mut c = Chart::sample(ChartType::Column);
    c.title = None;
    c.legend = None;
    c.text_size = Some(10.0);
    c.gridlines = true;
    c.categories = (1..=4).map(|i| format!("Category {i}")).collect();
    c.cat_label_text.typeface = Some("Calibri".into());
    c.cat_label_text.size = Some(10.0);
    c.val_label_text.typeface = Some("Calibri".into());
    c.val_label_text.size = Some(18.0);
    (c, 149.28, 108.97)
}

/// Each placed text: (text, frame-local baseline y).
fn texts((c, w, h): (Chart, f64, f64)) -> Vec<(String, f64)> {
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(0.0, 0.0, w, h)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    place_slide(&p, 0)
        .texts
        .iter()
        .filter_map(|t| {
            let g = t.layout.runs.iter().find_map(|r| r.glyphs.first())?;
            let at = t.transform * kurbo::Point::new(g.1, g.2);
            Some((t.body.text().trim().to_string(), at.y))
        })
        .collect()
}

/// The category labels' texts, in order.
fn cat_labels(t: &[(String, f64)], stem: &str) -> Vec<String> {
    t.iter().filter(|(s, _)| s.starts_with(stem)).map(|(s, _)| s.clone()).collect()
}

/// The plot height: the distance between the "0" and "10" value labels' baselines.
fn plot_height(t: &[(String, f64)]) -> f64 {
    let y = |s: &str| t.iter().find(|(x, _)| x == s).map(|p| p.1).unwrap_or_else(|| panic!("no value label {s}: {t:?}"));
    y("0") - y("10")
}

#[test]
fn cyrillic_labels_in_a_small_titled_chart_are_cut_to_kat_ellipsis() {
    let t = texts(chart_a());
    let labels = cat_labels(&t, "Кат");
    assert_eq!(labels, vec!["Кат…"; 4], "{t:?}");
}

#[test]
fn small_titled_chart_keeps_powerpoints_plot_height() {
    let t = texts(chart_a());
    let h = plot_height(&t);
    assert!((h - 39.0).abs() <= 2.0, "plot height {h:.2} pt, PowerPoint 39.0: {t:?}");
}

#[test]
fn latin_labels_in_a_small_chart_are_cut_to_categor_ellipsis() {
    let t = texts(chart_b());
    let labels = cat_labels(&t, "Categ");
    assert_eq!(labels, vec!["Categor…"; 4], "{t:?}");
}

#[test]
fn small_chart_keeps_powerpoints_plot_height() {
    let t = texts(chart_b());
    let h = plot_height(&t);
    assert!((h - 49.4).abs() <= 2.0, "plot height {h:.2} pt, PowerPoint 49.4: {t:?}");
}

/// Guard: labels that fit slanted in a roomy chart are drawn whole.
#[test]
fn roomy_chart_keeps_whole_slanted_labels() {
    let (c, _, _) = chart_b();
    let t = texts((c, 300.0, 300.0));
    let labels = cat_labels(&t, "Categ");
    assert_eq!(labels, (1..=4).map(|i| format!("Category {i}")).collect::<Vec<_>>(), "{t:?}");
}
