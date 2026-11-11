//! PDF export names each bookmark "Slide N: <title>" ("Slide N" without a title) and writes the
//! document's subject and keywords into the Info dictionary, as PowerPoint's Export to PDF does
//! (ISO 32000-1 §12.3.3 outlines, §14.3.3 document information dictionary).

use std::sync::Arc;

use deckcraft_model::text::TextBody;
use deckcraft_model::{PhType, Placeholder, Presentation, Shape, Slide};
use deckcraft_pdf::{PdfOptions, export};
use hayro_syntax::object::{Dict, String as PdfString};

fn title(text: &str) -> Shape {
    Shape { ph: Some(Placeholder { kind: PhType::Title, idx: 0, ..Default::default() }), text: Some(TextBody::from_text(text)), ..Default::default() }
}

fn deck() -> Presentation {
    let mut p = Presentation::default();
    let first = p.slides[0].clone();
    p.slides = vec![first.clone(), first.clone(), first];
    for (i, s) in p.slides.iter_mut().enumerate() {
        let s: &mut Slide = Arc::make_mut(s);
        s.shapes = match i {
            0 => vec![title("Quarterly Review")],
            1 => vec![],
            _ => vec![title("AGENDA")],
        };
    }
    p
}

fn text(s: PdfString<'_>) -> String {
    let b = s.as_bytes().to_vec();
    if b.starts_with(&[0xFE, 0xFF]) {
        let u: Vec<u16> = b[2..].chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&u)
    } else {
        b.iter().map(|&c| c as char).collect()
    }
}

fn labels(bytes: Vec<u8>) -> Vec<String> {
    let pdf = hayro_syntax::Pdf::new(bytes).unwrap();
    let catalog = pdf.xref().get::<Dict<'_>>(pdf.xref().root_id()).unwrap();
    let outlines = catalog.get::<Dict<'_>>(b"Outlines").unwrap();
    let mut out = Vec::new();
    let mut item = outlines.get::<Dict<'_>>(b"First");
    while let Some(d) = item {
        out.push(text(d.get::<PdfString<'_>>(b"Title").unwrap()));
        item = d.get::<Dict<'_>>(b"Next");
    }
    out
}

#[test]
fn bookmarks_are_labelled_like_powerpoint() {
    let bytes = export(&deck(), &PdfOptions::default()).unwrap();
    assert_eq!(labels(bytes), ["Slide 1: Quarterly Review", "Slide 2", "Slide 3: AGENDA"]);
}

#[test]
fn info_carries_subject_and_keywords() {
    let mut p = deck();
    p.props.title = "Deck title".into();
    p.props.subject = "Template".into();
    p.props.keywords = "2017 Fall update".into();
    let bytes = export(&p, &PdfOptions::default()).unwrap();
    let s = String::from_utf8_lossy(&bytes).into_owned();
    let has = |k: &str, v: &str| s.contains(&format!("/{k}({v})")) || s.contains(&format!("/{k} ({v})"));
    assert!(has("Subject", "Template"), "no /Subject");
    assert!(has("Keywords", "2017 Fall update"), "no /Keywords");
}

#[test]
fn empty_subject_and_keywords_are_omitted() {
    let bytes = export(&deck(), &PdfOptions::default()).unwrap();
    let s = String::from_utf8_lossy(&bytes).into_owned();
    assert!(!s.contains("/Subject") && !s.contains("/Keywords"));
}
