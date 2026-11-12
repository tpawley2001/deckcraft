//! Vector PDF export writes a symbol-font bullet that PowerPoint has no Unicode character for
//! (Wingdings codes outside its measured table, Monotype Sorts, any SYMBOL_CHARSET bullet font) into
//! the text layer as the private-use character U+F000 + code, as PowerPoint's Export to PDF does
//! (measured from its PDFs of real decks), not as the drawn look-alike or the plain letter.

use std::collections::HashMap;
use std::sync::Arc;

use deckcraft_model::text::{Bullet, FontAttrs, TextBody};
use deckcraft_model::{Presentation, Shape, ShapeId, Xfrm};
use deckcraft_pdf::{PageLayout, PdfOptions, export};
use hayro_syntax::content::ops::TypedInstruction;
use hayro_syntax::object::{Dict, Object, Stream};

/// A slide with one text box "Alpha\nBeta", each paragraph given a `code` bullet in `font`.
fn deck(code: char, font: &str, charset: Option<i8>) -> Presentation {
    let mut p = Presentation::default();
    let mut body = TextBody::from_text("Alpha\nBeta");
    for para in &mut body.paragraphs {
        para.props.bullet = Some(Bullet::Char { char: code.to_string() });
        para.props.bullet_font = Some(font.to_string());
        para.props.bullet_font_attrs = charset.map(|c| FontAttrs { charset: Some(c), ..Default::default() });
        para.props.margin_left = Some(36.0);
        para.props.indent = Some(-18.0);
    }
    let sh = Shape { id: ShapeId(740), xfrm: Some(Xfrm::new(60.0, 60.0, 500.0, 300.0)), text_box: true, text: Some(body), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

fn text_of(code: char, font: &str, charset: Option<i8>) -> String {
    let bytes = export(&deck(code, font, charset), &PdfOptions { layout: PageLayout::Slides, ..Default::default() }).expect("export");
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

fn assert_bullets(t: &str, want: char) {
    assert_eq!(t.matches(want).count(), 2, "one {want:?} (U+{:04X}) per paragraph: {t:?}", want as u32);
    assert!(t.find(want) < t.find("Alpha"), "the bullet comes before its paragraph: {t:?}");
}

#[test]
fn wingdings_0x77_outside_the_table_is_private_use() {
    assert_bullets(&text_of('w', "Wingdings", None), '\u{F077}');
}

#[test]
fn wingdings_0x6f_private_use_form_too() {
    assert_bullets(&text_of('\u{F06F}', "Wingdings", None), '\u{F06F}');
}

#[test]
fn monotype_sorts_letters_are_private_use() {
    assert_bullets(&text_of('l', "Monotype Sorts", None), '\u{F06C}');
    assert_bullets(&text_of('n', "Monotype Sorts", None), '\u{F06E}');
}

#[test]
fn any_symbol_charset_bullet_font_is_private_use() {
    assert_bullets(&text_of('\u{C8}', "Some Symbol Font", Some(2)), '\u{F0C8}');
}

#[test]
fn wingdings_table_codes_keep_their_characters() {
    assert_bullets(&text_of('\u{A7}', "Wingdings", None), '\u{25AA}');
    assert_bullets(&text_of('n', "Wingdings", None), '\u{25FC}');
}

#[test]
fn text_fonts_are_unchanged() {
    assert_bullets(&text_of('-', "Arial", None), '-');
}
