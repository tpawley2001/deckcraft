//! Text in a missing font that DeckCraft lays out with PowerPoint's measured widths (Broadway,
//! Stencil, Elephant, ...) is drawn with a stand-in face. Its exported PDF text must not carry
//! word-sized gaps inside words: PDF readers split "Text0_1" into "Tex t0_1" when a `TJ`
//! adjustment pushes a glyph more than about 0.1 em to the right. PowerPoint's PDF extracts whole
//! words.

use std::collections::HashMap;
use std::sync::Arc;

use deckcraft_fonts::FontDb;
use deckcraft_model::text::TextBody;
use deckcraft_model::{Presentation, Shape, ShapeId, Xfrm};
use deckcraft_pdf::{PageLayout, PdfOptions, export};
use hayro_syntax::content::ops::TypedInstruction;
use hayro_syntax::object::{Dict, Object, Stream};

/// No spaces: a stand-in's space may legitimately differ from the measured one.
const TEXT: &str = "Text0_1Id4[0,1]Hello";

/// The most a `TJ` adjustment may push the next glyph right, in thousandths of an em.
const MIN_ADJUST: f64 = -80.0;

fn deck(font: &str) -> Presentation {
    let mut p = Presentation::default();
    let mut body = TextBody::from_text(TEXT);
    for para in &mut body.paragraphs {
        for run in &mut para.runs {
            run.props.font = Some(font.into());
            run.props.size = Some(18.0);
        }
    }
    let sh = Shape { id: ShapeId(720), xfrm: Some(Xfrm::new(40.0, 60.0, 640.0, 120.0)), text_box: true, text: Some(body), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

/// The page's text (through each font's ToUnicode map) and every numeric `TJ` adjustment.
fn page_text_and_adjustments(bytes: &[u8]) -> (String, Vec<f64>) {
    let pdf = hayro_syntax::Pdf::new(bytes.to_vec()).expect("pdf");
    let page = &pdf.pages()[0];
    let resources = page.raw().get::<Dict<'_>>(b"Resources").expect("resources");
    let mut mapping = HashMap::<u16, String>::new();
    if let Some(fonts) = resources.get::<Dict<'_>>(b"Font") {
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
    }
    let mut text = String::new();
    let mut adjust = Vec::new();
    let append = |b: &[u8], text: &mut String| {
        for pair in b.chunks(2).filter(|c| c.len() == 2) {
            if let Some(s) = mapping.get(&u16::from_be_bytes([pair[0], pair[1]])) {
                text.push_str(s);
            }
        }
    };
    let mut ops = page.typed_operations();
    while let Some(op) = ops.next() {
        match op {
            TypedInstruction::ShowText(v) => append(v.0.as_bytes(), &mut text),
            TypedInstruction::ShowTexts(v) => {
                for o in v.0.iter::<Object<'_>>() {
                    match o {
                        Object::String(s) => append(s.as_bytes(), &mut text),
                        Object::Number(n) => adjust.push(n.as_f64()),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    (text, adjust)
}

fn check(font: &str) {
    if FontDb::global().has_family(font) {
        return; // installed: drawn in itself, no stand-in
    }
    assert!(deckcraft_fonts::has_measured_widths(font), "{font} has measured widths");
    let bytes = export(&deck(font), &PdfOptions { layout: PageLayout::Slides, ..Default::default() }).expect("export");
    let (text, adjust) = page_text_and_adjustments(&bytes);
    assert!(text.contains(TEXT), "{font}: page text {text:?} should contain {TEXT:?}");
    let worst = adjust.iter().copied().fold(f64::INFINITY, f64::min);
    assert!(
        adjust.iter().all(|a| *a >= MIN_ADJUST),
        "{font}: a TJ adjustment of {worst} opens a word-sized gap (readers split the word); all: {adjust:?}"
    );
}

#[test]
fn broadway_stand_in_has_no_gaps_inside_words() {
    check("Broadway");
}

#[test]
fn stencil_stand_in_has_no_gaps_inside_words() {
    check("Stencil");
}

#[test]
fn elephant_stand_in_has_no_gaps_inside_words() {
    check("Elephant");
}

/// Control: a font laid out with its own (or a metric-compatible) face (passes before and after).
#[test]
fn installed_font_text_is_whole() {
    let bytes = export(&deck("Arial"), &PdfOptions { layout: PageLayout::Slides, ..Default::default() }).expect("export");
    let (text, adjust) = page_text_and_adjustments(&bytes);
    assert!(text.contains(TEXT), "page text {text:?}");
    assert!(adjust.iter().all(|a| *a >= MIN_ADJUST), "{adjust:?}");
}
