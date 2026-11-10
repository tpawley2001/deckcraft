//! Chart styles 17-24 cast the theme's outer shadow under bars and bubbles (ECMA-376 Part 1
//! §20.1.4.1.12), drawn through a blur filter. Exporting such a slide to PDF lays the chart's text
//! out for the PDF text layer; that layout must not run on a multi-threaded canvas, which cannot
//! run filters (the export used to fail with "Filter effects are not yet supported in
//! multi-threaded rendering").

use std::sync::Arc;

use deckcraft_model::chart::ChartType;
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_pdf::{PdfOptions, export};
use deckcraft_render::panics_caught;

fn chart_shape(style: u32) -> Shape {
    let mut c = Chart::sample(ChartType::Column);
    c.style = style;
    Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(100.0, 100.0, 500.0, 300.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() }
}

fn deck_with(shape: Shape) -> Presentation {
    let mut p = Presentation::default();
    Arc::make_mut(&mut p.slides[0]).shapes = vec![shape];
    p
}

fn assert_exports(p: &Presentation, what: &str) {
    let before = panics_caught();
    let pdf = export(p, &PdfOptions::default()).unwrap_or_else(|e| panic!("{what}: PDF export failed: {e}"));
    assert!(pdf.starts_with(b"%PDF"), "{what}: not a PDF");
    assert_eq!(panics_caught(), before, "{what}: a render panic was caught during export");
}

#[test]
fn shadowed_chart_exports_to_pdf() {
    for style in [17, 18, 20, 24] {
        assert_exports(&deck_with(chart_shape(style)), &format!("style {style} chart"));
    }
}

#[test]
fn unshadowed_chart_still_exports_to_pdf() {
    assert_exports(&deck_with(chart_shape(2)), "style 2 chart");
}

#[test]
fn grouped_shadowed_chart_exports_to_pdf() {
    let g = Shape {
        id: ShapeId(800),
        xfrm: Some(Xfrm::new(100.0, 100.0, 500.0, 300.0)),
        kind: ShapeKind::Group { children: vec![chart_shape(18)], child: Xfrm::new(100.0, 100.0, 500.0, 300.0) },
        ..Default::default()
    };
    assert_exports(&deck_with(g), "grouped style 18 chart");
}
