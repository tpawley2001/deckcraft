//! Vector PDF export writes a paragraph's bullet or auto-number as text (copyable, searchable), as
//! PowerPoint's Export to PDF does, not as glyph outlines.

use std::collections::HashMap;
use std::sync::Arc;

use deckcraft_model::text::{Bullet, TextBody};
use deckcraft_model::{Presentation, Shape, ShapeId, Xfrm};
use deckcraft_pdf::{PageLayout, PdfOptions, export};
use hayro_syntax::content::ops::TypedInstruction;
use hayro_syntax::object::{Dict, Object, Stream};

/// A slide with one text box of `text` (one paragraph per line), each paragraph given `bullet`.
fn deck(text: &str, bullet: Option<Bullet>) -> Presentation {
    let mut p = Presentation::default();
    let mut body = TextBody::from_text(text);
    for para in &mut body.paragraphs {
        para.props.bullet = bullet.clone();
        para.props.margin_left = Some(36.0);
        para.props.indent = Some(-18.0);
    }
    let sh = Shape { id: ShapeId(700), xfrm: Some(Xfrm::new(60.0, 60.0, 500.0, 300.0)), text_box: true, text: Some(body), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

fn pdf_text(p: &Presentation) -> String {
    let bytes = export(p, &PdfOptions { layout: PageLayout::Slides, ..Default::default() }).expect("export");
    page_text(&bytes)
}

/// The text a page shows, in content-stream order, decoded through each font's ToUnicode map.
fn page_text(bytes: &[u8]) -> String {
    let pdf = hayro_syntax::Pdf::new(bytes.to_vec()).expect("pdf");
    let page = &pdf.pages()[0];
    let resources = page.raw().get::<Dict<'_>>(b"Resources").expect("resources");
    let Some(fonts) = resources.get::<Dict<'_>>(b"Font") else { return String::new() };
    let mut mapping = HashMap::<u16, String>::new();
    for key in fonts.keys() {
        let font = fonts.get::<Dict<'_>>(key).expect("font");
        let Some(cmap) = font.get::<Stream<'_>>(b"ToUnicode") else { continue };
        let cmap = cmap.decoded().expect("cmap").into_owned();
        let cmap = String::from_utf8_lossy(&cmap).into_owned();
        let mut in_map = false;
        for line in cmap.lines() {
            if line.ends_with("beginbfchar") {
                in_map = true;
            } else if line == "endbfchar" {
                in_map = false;
            } else if in_map {
                let parts: Vec<_> = line.split_whitespace().collect();
                let (Some(cid), Some(value)) = (parts.first(), parts.get(1)) else { continue };
                let Ok(cid) = u16::from_str_radix(cid.trim_matches(['<', '>']), 16) else { continue };
                let units: Vec<u16> = value
                    .trim_matches(['<', '>'])
                    .as_bytes()
                    .chunks(4)
                    .filter_map(|c| u16::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok())
                    .collect();
                mapping.entry(cid).or_insert_with(|| String::from_utf16_lossy(&units));
            }
        }
    }
    let mut text = String::new();
    let mut append = |b: &[u8]| {
        for pair in b.chunks(2).filter(|c| c.len() == 2) {
            if let Some(s) = mapping.get(&u16::from_be_bytes([pair[0], pair[1]])) {
                text.push_str(s);
            }
        }
    };
    let mut ops = page.typed_operations();
    while let Some(op) = ops.next() {
        match op {
            TypedInstruction::ShowText(v) => append(v.0.as_bytes()),
            TypedInstruction::ShowTexts(v) => {
                for o in v.0.iter::<Object<'_>>() {
                    if let Object::String(s) = o {
                        append(s.as_bytes());
                    }
                }
            }
            _ => {}
        }
    }
    text
}

#[test]
fn bullet_characters_are_page_text() {
    let t = pdf_text(&deck("Alpha\nBeta", Some(Bullet::Char { char: "\u{2022}".into() })));
    assert!(t.contains("Alpha") && t.contains("Beta"), "{t:?}");
    assert_eq!(t.matches('\u{2022}').count(), 2, "one bullet per paragraph as text: {t:?}");
    assert!(t.find('\u{2022}') < t.find("Alpha"), "the bullet comes before its paragraph: {t:?}");
}

#[test]
fn auto_numbers_are_page_text() {
    let t = pdf_text(&deck("One\nTwo\nThree", Some(Bullet::AutoNum { scheme: "arabicPeriod".into(), start_at: 1 })));
    for (label, para) in [("1.", "One"), ("2.", "Two"), ("3.", "Three")] {
        let (Some(l), Some(p)) = (t.find(label), t.find(para)) else { panic!("{label:?} and {para:?} on the page: {t:?}") };
        assert!(l < p, "{label:?} before {para:?}: {t:?}");
    }
}

#[test]
fn plain_text_still_exports() {
    let t = pdf_text(&deck("Alpha\nBeta", None));
    assert!(t.contains("Alpha") && t.contains("Beta") && !t.contains('\u{2022}'), "{t:?}");
}
