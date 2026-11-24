//! A chart title whose runs differ in style (`Chart::title_runs`) is drawn run by run: a bold run
//! is heavier than the same text regular, and a second paragraph at a smaller size is a smaller line.
use crate::{RenderOpts, render_slide};
use deckcraft_model::chart::{ChartType, TitleRun};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use std::sync::Arc;

/// Dark pixels (min channel < 128) per row in the top 120 px of a 600 x 400 chart at 80, 50.
fn title_ink_rows(c: Chart) -> Vec<u32> {
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes =
        vec![Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(80.0, 50.0, 600.0, 400.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() }];
    let img = render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
    (50..170u32)
        .map(|y| {
            (80..680u32)
                .filter(|x| {
                    let px = img.pixel(*x, y);
                    px[0] < 128 && px[1] < 128 && px[2] < 128
                })
                .count() as u32
        })
        .collect()
}

/// A chart with no series and no legend: only the title is drawn, regular, 20 pt.
fn titled(text: &str, runs: Vec<TitleRun>) -> Chart {
    let mut c = Chart::sample(ChartType::Column);
    c.series.clear();
    c.legend = None;
    c.title = Some(text.into());
    c.title_bold = Some(false);
    c.title_size = Some(20.0);
    c.implicit_format = true;
    c.title_runs = runs;
    c
}

fn run(text: &str, bold: Option<bool>, size: Option<f64>, new_paragraph: bool) -> TitleRun {
    TitleRun { text: text.into(), bold, italic: None, size, new_paragraph }
}

#[test]
fn a_bold_run_draws_heavier_than_the_plain_title() {
    let plain: u32 = title_ink_rows(titled("Test title", vec![])).iter().sum();
    let mixed: u32 =
        title_ink_rows(titled("Test title", vec![run("Test ", Some(false), None, false), run("title", Some(true), None, false)])).iter().sum();
    assert!(plain > 0, "the plain title drew no ink");
    // "title" bold adds ink; the whole title in bold would add more (the mixed one sits between).
    let bold: u32 = title_ink_rows({
        let mut c = titled("Test title", vec![]);
        c.title_bold = Some(true);
        c
    })
    .iter()
    .sum();
    assert!(mixed > plain + plain / 20, "the bold run drew no heavier: plain {plain}, mixed {mixed}");
    assert!(mixed < bold, "the regular run drew bold too: mixed {mixed}, all bold {bold}");
}

/// Height in px of each band of consecutive inked rows.
fn line_heights(rows: &[u32]) -> Vec<usize> {
    let mut out = vec![];
    let mut cur = 0;
    for r in rows {
        if *r > 0 {
            cur += 1;
        } else if cur > 0 {
            out.push(cur);
            cur = 0;
        }
    }
    if cur > 0 {
        out.push(cur);
    }
    out
}

#[test]
fn a_smaller_second_paragraph_draws_a_smaller_line() {
    // Same capital-only text on both lines so ink height tracks the size.
    let rows = title_ink_rows(titled("HEIGHT\nHEIGHT", vec![run("HEIGHT", None, Some(24.0), false), run("HEIGHT", None, Some(12.0), true)]));
    let lines = line_heights(&rows);
    assert_eq!(lines.len(), 2, "expected two title lines, got {lines:?}");
    // Cap height scales with size: the 12 pt line about half the 24 pt one (allow AA slack).
    let (a, b) = (lines[0] as f64, lines[1] as f64);
    assert!(b < a * 0.7 && b > a * 0.3, "line heights {lines:?} don't follow 24 pt / 12 pt");
}

#[test]
fn a_plain_title_draws_as_before() {
    // No runs: unchanged path; one line of ink.
    let lines = line_heights(&title_ink_rows(titled("HEIGHT", vec![])));
    assert_eq!(lines.len(), 1, "{lines:?}");
}
