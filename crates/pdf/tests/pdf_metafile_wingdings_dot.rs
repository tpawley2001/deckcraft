//! A Wingdings round dot (0x6C) in a WMF picture, drawn as a disc where Wingdings is not
//! installed, is painted once (the disc, as a path) while its character stays in the PDF text
//! layer as invisible text: one U+26AB per dot, no second visible dot.

use std::collections::HashMap;
use std::sync::Arc;

use deckcraft_model::style::PictureFill;
use deckcraft_model::{Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_pdf::{PageLayout, PdfOptions, export};
use hayro_syntax::content::ops::TypedInstruction;
use hayro_syntax::object::{Dict, Object, Stream};

/// A placeable WMF, 2880 x 1440 twips at 1440 per inch, with `records` (function, params).
fn wmf(records: &[(u16, Vec<u8>)]) -> Vec<u8> {
    let mut body = Vec::new();
    for (func, params) in records {
        let mut p = params.clone();
        if p.len() % 2 == 1 {
            p.push(0);
        }
        body.extend(((6 + p.len()) as u32 / 2).to_le_bytes());
        body.extend(func.to_le_bytes());
        body.extend(p);
    }
    body.extend([3, 0, 0, 0, 0, 0]);
    let mut f = 0x9AC6_CDD7u32.to_le_bytes().to_vec();
    f.extend(0u16.to_le_bytes());
    for v in [0i16, 0, 2880, 1440] {
        f.extend(v.to_le_bytes());
    }
    f.extend(1440u16.to_le_bytes());
    f.extend(0u32.to_le_bytes());
    f.extend(0u16.to_le_bytes());
    let total = (f.len() + 18 + body.len()) / 2;
    for v in [1u16, 9, 0x300] {
        f.extend(v.to_le_bytes());
    }
    f.extend((total as u32).to_le_bytes());
    f.extend(16u16.to_le_bytes());
    f.extend(0u32.to_le_bytes());
    f.extend(0u16.to_le_bytes());
    f.extend(body);
    f
}

fn i16s(v: &[i32]) -> Vec<u8> {
    v.iter().flat_map(|x| (*x as i16).to_le_bytes()).collect()
}

/// CREATEFONTINDIRECT (`face`, 400 twips high, `charset`), SELECTOBJECT, TEXTOUT `text` at
/// (`x`, 700), DELETEOBJECT; one block of records per (face, charset, text, x).
fn texts(items: &[(&str, u8, &[u8], i32)]) -> Vec<u8> {
    let mut records = Vec::new();
    for (face, charset, text, x) in items {
        let mut lf = i16s(&[-400, 0, 0, 0, 400]);
        lf.extend([0, 0, 0, *charset, 0, 0, 0, 0]);
        let mut name = [0u8; 32];
        for (d, s) in name.iter_mut().zip(face.as_bytes()) {
            *d = *s;
        }
        lf.extend(name);
        let mut t = i16s(&[text.len() as i32]);
        t.extend(*text);
        if text.len() % 2 == 1 {
            t.push(0);
        }
        t.extend(i16s(&[700, *x]));
        records.push((0x02FB, lf));
        records.push((0x012D, i16s(&[0])));
        records.push((0x0521, t));
        records.push((0x01F0, i16s(&[0])));
    }
    wmf(&records)
}

fn export_of(picture: Vec<u8>) -> Vec<u8> {
    let mut p = Presentation::default();
    let media = p.add_media("image1.wmf", "image/x-wmf", picture).expect("media");
    let fill = PictureFill { media, ..Default::default() };
    let sh = Shape { id: ShapeId(610), xfrm: Some(Xfrm::new(100.0, 100.0, 400.0, 200.0)), kind: ShapeKind::Picture { fill }, ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    export(&p, &PdfOptions { layout: PageLayout::Slides, dpi: 72.0, ..Default::default() }).expect("export")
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

/// SYMBOL_CHARSET, as Wingdings text in real metafiles carries.
const SYMBOL: u8 = 2;
const ANSI: u8 = 0;

fn count(hay: &[u8], needle: &[u8]) -> usize {
    hay.windows(needle.len()).filter(|w| *w == needle).count()
}

#[test]
fn wingdings_dot_disc_keeps_its_character_as_invisible_text() {
    let pdf = export_of(texts(&[("Wingdings", SYMBOL, b"lll", 100)]));
    assert_eq!(page_text(&pdf).matches('\u{26AB}').count(), 3, "one U+26AB per dot");
    assert!(count(&pdf, b"/Type/ExtGState/ca 0>>") > 0, "the dots' text is written unpainted under the discs");
    // Plain text in the same picture is painted as text, with no invisible layer.
    let plain = export_of(texts(&[("Arial", ANSI, b"Key", 100)]));
    assert_eq!(count(&plain, b"/Type/ExtGState/ca 0>>"), 0);
}
