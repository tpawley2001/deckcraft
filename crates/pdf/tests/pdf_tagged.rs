//! PDF export writes a tagged PDF (ISO 32000-1 §14.7 logical structure, §14.8 tagged PDF), as
//! PowerPoint's Export to PDF does by default: the catalog carries `/MarkInfo <</Marked true>>` and
//! a `/StructTreeRoot`.

use std::sync::Arc;

use deckcraft_model::text::TextBody;
use deckcraft_model::{PhType, Placeholder, Presentation, Shape, Slide};
use deckcraft_pdf::{PdfOptions, export};
use hayro_syntax::object::Dict;

fn ph(kind: PhType, idx: u32, text: &str) -> Shape {
    Shape { ph: Some(Placeholder { kind, idx, ..Default::default() }), text: Some(TextBody::from_text(text)), ..Default::default() }
}

fn deck() -> Presentation {
    let mut p = Presentation::default();
    let first = p.slides[0].clone();
    p.slides = vec![first.clone(), first];
    for (i, s) in p.slides.iter_mut().enumerate() {
        let s: &mut Slide = Arc::make_mut(s);
        s.shapes = vec![ph(PhType::Title, 0, if i == 0 { "Quarterly Review" } else { "Agenda" }), ph(PhType::Body, 1, "First point\nSecond point")];
    }
    p
}

/// (MarkInfo /Marked is true, a StructTreeRoot dictionary is present) for the exported bytes.
fn tagging(bytes: Vec<u8>) -> (bool, bool) {
    let pdf = hayro_syntax::Pdf::new(bytes).unwrap();
    let catalog = pdf.xref().get::<Dict<'_>>(pdf.xref().root_id()).unwrap();
    let marked = catalog.get::<Dict<'_>>(b"MarkInfo").and_then(|m| m.get::<bool>(b"Marked")).unwrap_or(false);
    let root = catalog.get::<Dict<'_>>(b"StructTreeRoot").is_some();
    (marked, root)
}

#[test]
fn vector_export_is_tagged() {
    let bytes = export(&deck(), &PdfOptions::default()).unwrap();
    assert_eq!(tagging(bytes), (true, true));
}

#[test]
fn raster_export_with_text_layer_is_tagged() {
    let opts = PdfOptions { vector: false, ..PdfOptions::default() };
    let bytes = export(&deck(), &opts).unwrap();
    assert_eq!(tagging(bytes), (true, true));
}
