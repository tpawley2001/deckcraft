//! A series' marker size (`c:size`, ECMA-376 Part 1 21.2.2.175) and symbol survive a save and a
//! reopen.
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
fn marker_symbol_and_size_are_kept() {
    let mut c = Chart::sample(ChartType::LineMarkers);
    c.series.truncate(2);
    c.series[0].marker = Some("triangle".into());
    c.series[0].marker_size = Some(12.0);
    c.series[1].marker = None;
    c.series[1].marker_size = None;
    let back = round_trip(c);
    assert_eq!(back.series[0].marker.as_deref(), Some("triangle"));
    assert_eq!(back.series[0].marker_size, Some(12.0));
    assert_eq!(back.series[1].marker_size, None, "no c:size written for an automatic size");
    // Edited after import (no verbatim chart part), the size is still written.
    let again = round_trip(Chart { raw: None, ..back });
    assert_eq!(again.series[0].marker_size, Some(12.0));
}

#[test]
fn marker_size_is_clamped_to_the_schema_range() {
    for (size, want) in [(1.0, 2.0), (90.0, 72.0), (5.0, 5.0)] {
        let mut c = Chart::sample(ChartType::LineMarkers);
        c.series[0].marker = Some("square".into());
        c.series[0].marker_size = Some(size);
        assert_eq!(round_trip(c).series[0].marker_size, Some(want), "c:size {size}");
    }
}
