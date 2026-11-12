//! Symbol-font (SYMBOL_CHARSET) letters in a metafile picture (the Greek letters of an equation
//! preview) export to the PDF text layer as the private-use codes U+F000 + code, as PowerPoint's
//! Export to PDF writes them (measured on 25 real decks with equation pictures: PowerPoint's text
//! layer has U+F072 U+F064 U+F06D U+F061... and no Greek U+0391-U+03C9 for them), while the glyphs
//! drawn stay the Greek letters. The operators keep their real characters (`=`, U+2212).

use std::collections::HashMap;
use std::sync::Arc;

use deckcraft_model::style::{PictureAdjust, PictureFill};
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

/// CREATEFONTINDIRECT (`face`, 400 twips high, `charset`), SELECTOBJECT 0, TEXTOUT "(1+2)=3-4".
fn text_in(face: &str, charset: u8, s: &[u8]) -> Vec<u8> {
    let mut lf = i16s(&[-400, 0, 0, 0, 400]);
    lf.extend([0, 0, 0, charset, 0, 0, 0, 0]);
    let mut name = [0u8; 32];
    for (d, c) in name.iter_mut().zip(face.as_bytes()) {
        *d = *c;
    }
    lf.extend(name);
    let mut t = i16s(&[i32::try_from(s.len()).unwrap()]);
    t.extend(s);
    if s.len() % 2 == 1 {
        t.push(0);
    }
    t.extend(i16s(&[700, 100]));
    wmf(&[(0x02FB, lf), (0x012D, i16s(&[0])), (0x0521, t)])
}

fn deck(picture: Vec<u8>, adjust: PictureAdjust) -> Presentation {
    let mut p = Presentation::default();
    let media = p.add_media("image1.wmf", "image/x-wmf", picture).expect("media");
    let fill = PictureFill { media, adjust, ..Default::default() };
    let sh = Shape { id: ShapeId(600), xfrm: Some(Xfrm::new(100.0, 100.0, 400.0, 200.0)), kind: ShapeKind::Picture { fill }, ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

fn export_of(picture: Vec<u8>, adjust: PictureAdjust) -> Vec<u8> {
    export(&deck(picture, adjust), &PdfOptions { layout: PageLayout::Slides, dpi: 72.0, ..Default::default() }).expect("export")
}

/// The text the first page shows, decoded through each font's ToUnicode map (two-byte CIDs).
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

fn greek_count(text: &str) -> usize {
    text.chars().filter(|c| ('\u{391}'..='\u{3C9}').contains(c)).count()
}

#[test]
fn symbol_greek_letters_are_private_use_codes() {
    let text = page_text(&export_of(text_in("Symbol", 2, b"rdab"), PictureAdjust::default()));
    assert!(text.contains("\u{F072}\u{F064}\u{F061}\u{F062}"), "U+F072 U+F064 U+F061 U+F062 in the text layer: {text:?}");
    assert_eq!(greek_count(&text), 0, "no Greek characters in the text layer: {text:?}");
}

#[test]
fn symbol_mu_and_uppercase_delta_are_private_use_codes() {
    let text = page_text(&export_of(text_in("Symbol", 2, b"mDl"), PictureAdjust::default()));
    assert!(text.contains("\u{F06D}\u{F044}\u{F06C}"), "U+F06D U+F044 U+F06C in the text layer: {text:?}");
    assert_eq!(greek_count(&text), 0, "{text:?}");
}

#[test]
fn symbol_operators_stay_real_characters_between_greek_letters() {
    let text = page_text(&export_of(text_in("Symbol", 2, b"r=d-2"), PictureAdjust::default()));
    assert!(text.contains("\u{F072}=\u{F064}\u{2212}2"), "{text:?}");
}

/// Control: a Latin font keeps its own letters.
#[test]
fn times_letters_stay_latin() {
    let text = page_text(&export_of(text_in("Times New Roman", 0, b"rdab"), PictureAdjust::default()));
    assert!(text.contains("rdab"), "{text:?}");
}
