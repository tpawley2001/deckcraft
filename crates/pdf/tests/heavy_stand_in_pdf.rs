//! A missing "Arial Black" is drawn in its stand-in's black-weight face in exported PDFs too: the
//! embedded font is the stand-in's black instance under its own name, not its thin or light
//! default instance.

use std::sync::Arc;

use deckcraft_fonts::FontDb;
use deckcraft_model::text::TextBody;
use deckcraft_model::{Shape, ShapeId, Xfrm};
use deckcraft_pdf::{PageLayout, PdfOptions, export};

fn arial_black_deck() -> deckcraft_model::Presentation {
    let mut p = deckcraft_model::defaults::new_presentation(None);
    let mut body = TextBody::from_text("Heavy headline");
    for paragraph in &mut body.paragraphs {
        for run in &mut paragraph.runs {
            run.props.font = Some("Arial Black".into());
            run.props.size = Some(40.0);
        }
    }
    let shape = Shape { id: ShapeId(9100), xfrm: Some(Xfrm::new(20.0, 20.0, 900.0, 200.0)), text: Some(body), ..Default::default() };
    if let Some(slide) = p.slides.first_mut() {
        Arc::make_mut(slide).shapes = vec![shape];
    }
    p
}

/// Every `/BaseFont` name in the file.
fn base_fonts(bytes: &[u8]) -> Vec<String> {
    let pdf = hayro_syntax::Pdf::new(bytes.to_vec()).expect("parse");
    let mut names = Vec::new();
    for obj in pdf.objects() {
        if let hayro_syntax::object::Object::Dict(d) = obj
            && let Some(n) = d.get::<hayro_syntax::object::Name<'_>>(b"BaseFont".as_slice())
        {
            names.push(String::from_utf8_lossy(n.as_ref()).into_owned());
        }
    }
    names
}

#[test]
fn missing_arial_black_embeds_a_heavy_face() {
    if FontDb::global().has_family("Arial Black") {
        return; // installed: drawn in itself
    }
    let p = arial_black_deck();
    assert!(!p.slides.is_empty());
    let bytes = export(&p, &PdfOptions { layout: PageLayout::Slides, ..Default::default() }).expect("export");
    let names = base_fonts(&bytes);
    assert!(!names.is_empty());
    for n in &names {
        assert!(!n.ends_with("Thin") && !n.ends_with("Light"), "{n}: the stand-in's default instance, not its black one");
    }
}
