//! Greek letters typed in the Symbol font (a Symbol run holding the Latin key, "g" for gamma) are
//! written into the exported PDF's text layer as the private-use character U+F000 + code, as
//! PowerPoint's Export to PDF does (measured from its PDFs of real decks), not as the Latin letter.

use std::collections::HashMap;
use std::sync::Arc;

use deckcraft_model::text::{Run, RunProps, TextBody};
use deckcraft_model::{Presentation, Shape, ShapeId, Xfrm};
use deckcraft_pdf::{PageLayout, PdfOptions, export};
use hayro_syntax::content::ops::TypedInstruction;
use hayro_syntax::object::{Dict, Object, Stream};

/// One text box: "x-ray and " in Arial, `text` in `font`, then `tail` in Arial.
fn deck(text: &str, font: &str, tail: &str) -> Presentation {
    let mut p = Presentation::default();
    let arial = RunProps { font: Some("Arial".into()), size: Some(18.0), ..Default::default() };
    let own = RunProps { font: Some(font.into()), size: Some(18.0), ..Default::default() };
    let mut body = TextBody::from_text("");
    body.paragraphs[0].runs = vec![Run::with("x-ray and ", arial.clone()), Run::with(text, own), Run::with(tail, arial)];
    let sh = Shape { id: ShapeId(750), xfrm: Some(Xfrm::new(40.0, 60.0, 640.0, 120.0)), text_box: true, text: Some(body), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

fn text_of(text: &str, font: &str, tail: &str) -> String {
    let bytes = export(&deck(text, font, tail), &PdfOptions { layout: PageLayout::Slides, ..Default::default() }).expect("export");
    page_text(&bytes)
}

/// The text a page shows, in content-stream order, each string decoded through the ToUnicode map
/// of the font selected for it (`Tf`).
fn page_text(bytes: &[u8]) -> String {
    let pdf = hayro_syntax::Pdf::new(bytes.to_vec()).expect("pdf");
    let page = &pdf.pages()[0];
    let resources = page.raw().get::<Dict<'_>>(b"Resources").expect("resources");
    let Some(fonts) = resources.get::<Dict<'_>>(b"Font") else { return String::new() };
    let mut maps = HashMap::<Vec<u8>, HashMap<u16, String>>::new();
    for key in fonts.keys() {
        let name = key.as_ref().to_vec();
        let font = fonts.get::<Dict<'_>>(key).expect("font");
        let Some(cmap) = font.get::<Stream<'_>>(b"ToUnicode") else { continue };
        let mapping = maps.entry(name).or_default();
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
    let mut current: Vec<u8> = Vec::new();
    let append = |text: &mut String, current: &[u8], b: &[u8]| {
        let Some(mapping) = maps.get(current) else { return };
        for pair in b.chunks(2).filter(|c| c.len() == 2) {
            if let Some(s) = mapping.get(&u16::from_be_bytes([pair[0], pair[1]])) {
                text.push_str(s);
            }
        }
    };
    let mut ops = page.typed_operations();
    while let Some(op) = ops.next() {
        match op {
            TypedInstruction::TextFont(v) => current = v.0.as_ref().to_vec(),
            TypedInstruction::ShowText(v) => append(&mut text, &current, v.0.as_bytes()),
            TypedInstruction::ShowTexts(v) => {
                for o in v.0.iter::<Object<'_>>() {
                    if let Object::String(s) = o {
                        append(&mut text, &current, s.as_bytes());
                    }
                }
            }
            _ => {}
        }
    }
    text
}

#[test]
fn symbol_gamma_before_ray() {
    let t = text_of("g", "Symbol", "ray radiation");
    assert!(t.contains("\u{F067}ray radiation"), "{t:?}");
    assert!(!t.contains("gray"), "{t:?}");
}

#[test]
fn symbol_capital_delta() {
    let t = text_of("D", "Symbol", "mag");
    assert!(t.contains("\u{F044}mag"), "{t:?}");
}

#[test]
fn symbol_several_letters() {
    let t = text_of("pa", "Symbol", " end");
    assert!(t.contains("\u{F070}\u{F061} end"), "{t:?}");
}

#[test]
fn letters_in_other_fonts_are_unchanged() {
    let t = text_of("g", "Times New Roman", "ray radiation");
    assert!(t.contains("x-ray and gray radiation"), "{t:?}");
}
