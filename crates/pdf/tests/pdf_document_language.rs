//! Exported PDFs carry the catalog `/Lang` entry (ISO 32000-1 §14.9.2.1) the way PowerPoint's
//! Export to PDF writes it: the primary subtag of the first `lang` in the presentation's
//! `p:defaultTextStyle` (`a:defPPr` first, then `a:lvl1pPr`..`a:lvl9pPr`), else `en`.

use deckcraft_model::Presentation;
use deckcraft_model::text::{LevelStyle, ListStyle};
use deckcraft_pdf::{PageLayout, PdfOptions, export};
use hayro_syntax::object::{Dict, Object};

fn level(lang: &str) -> LevelStyle {
    let run = deckcraft_model::text::RunProps { lang: Some(lang.to_string()), ..Default::default() };
    LevelStyle { run, ..Default::default() }
}

/// A one-slide deck whose default text style has `def` on `a:defPPr` and `lvl1` on `a:lvl1pPr`.
fn deck(def: Option<&str>, lvl1: Option<&str>) -> Presentation {
    let mut p = deckcraft_model::defaults::new_presentation(None);
    let mut style = ListStyle { default: def.map(|l| Box::new(level(l))), ..Default::default() };
    if let Some(l) = lvl1 {
        style.set(0, level(l));
    }
    p.default_text_style = style;
    p
}

/// The catalog's `/Lang` string, if any.
fn catalog_lang(bytes: Vec<u8>) -> Option<String> {
    let pdf = hayro_syntax::Pdf::new(bytes).expect("parse");
    let xref = pdf.xref();
    let root: Dict<'_> = xref.get(xref.root_id()).expect("catalog");
    let lang = root.get::<Object<'_>>(b"Lang".as_slice())?;
    match lang {
        Object::String(s) => Some(String::from_utf8_lossy(s.as_bytes()).into_owned()),
        _ => None,
    }
}

fn lang_of(p: &Presentation, layout: PageLayout) -> Option<String> {
    let opts = PdfOptions { layout, ..Default::default() };
    catalog_lang(export(p, &opts).expect("export"))
}

#[test]
fn lang_is_the_primary_subtag_of_the_first_default_text_style_lang() {
    let cases: [(Option<&str>, Option<&str>, &str); 7] = [
        (Some("de-DE"), None, "de"),
        (None, Some("ru-RU"), "ru"),
        (Some("en-US"), Some("fr-FR"), "en"),
        (None, None, "en"),
        (Some("zh-CN"), None, "zh"),
        (Some("LID4096"), None, "en"),
        (Some("PT-br"), None, "pt"),
    ];
    for (def, lvl1, want) in cases {
        let p = deck(def, lvl1);
        assert_eq!(lang_of(&p, PageLayout::Slides).as_deref(), Some(want), "defPPr {def:?}, lvl1 {lvl1:?}");
    }
}

#[test]
fn notes_and_handouts_carry_the_language_too() {
    let p = deck(Some("fr-FR"), None);
    assert_eq!(lang_of(&p, PageLayout::Notes).as_deref(), Some("fr"));
    assert_eq!(lang_of(&p, PageLayout::Handouts { per_page: 6 }).as_deref(), Some("fr"));
}
