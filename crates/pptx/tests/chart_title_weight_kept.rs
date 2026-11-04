//! A chart title's weight (`b` on its runs) and the whole chart's text size (`c:chartSpace/c:txPr`)
//! survive a save and a reopen, so the saved title draws as it did: a title without a size of its
//! own is drawn 1.2 times the chart's text size, and bold unless the file says `b="0"`.
use std::sync::Arc;

use deckcraft_model::chart::{Chart, ChartType};
use deckcraft_model::{Shape, ShapeKind, defaults};

fn round_trip(c: Chart) -> Chart {
    let mut p = defaults::new_presentation(None);
    let slide = Arc::make_mut(p.slides.first_mut().expect("slide"));
    slide.shapes.clear();
    slide.shapes.push(Shape { kind: ShapeKind::Chart(Box::new(c)), ..Default::default() });
    let p = deckcraft_pptx::import(&deckcraft_pptx::export(&p).expect("export")).expect("import");
    p.slides
        .iter()
        .flat_map(|s| &s.shapes)
        .find_map(|s| match &s.kind {
            ShapeKind::Chart(c) => Some(c.as_ref().clone()),
            _ => None,
        })
        .expect("chart")
}

#[test]
fn regular_title_and_chart_text_size_are_kept() {
    let mut c = Chart::sample(ChartType::Column);
    c.title_bold = Some(false);
    c.title_size = Some(18.62);
    c.chart_text_size = Some(11.97);
    let back = round_trip(c);
    assert_eq!((back.title_bold, back.title_size, back.chart_text_size), (Some(false), Some(18.62), Some(11.97)));
    // Rebuilt from the model, not the kept part.
    let again = round_trip(Chart { raw: None, ..back });
    assert_eq!((again.title_bold, again.title_size, again.chart_text_size), (Some(false), Some(18.62), Some(11.97)));
}

#[test]
fn bare_title_stays_bare() {
    let mut c = Chart::sample(ChartType::Column);
    c.chart_text_size = Some(18.0);
    let back = round_trip(c);
    assert_eq!((back.title_bold, back.title_size, back.chart_text_size), (None, None, Some(18.0)));
}
