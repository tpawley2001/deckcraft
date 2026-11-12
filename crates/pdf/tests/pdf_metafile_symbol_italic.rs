//! Italic Symbol-font (SYMBOL_CHARSET) text in a metafile picture, such as the Greek letters of an
//! equation preview, exports slanted and in a serif face, as PowerPoint's Export to PDF draws it
//! (SymbolMT, slanted), not upright in a sans fallback.

use std::collections::HashMap;
use std::sync::Arc;

use deckcraft_model::style::PictureFill;
use deckcraft_model::{Presentation, Shape, ShapeId, ShapeKind, Xfrm};
use deckcraft_pdf::{PageLayout, PdfOptions, export};
use hayro_syntax::content::ops::TypedInstruction;
use hayro_syntax::object::{Dict, Name, Object, Stream};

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

/// CREATEFONTINDIRECT (`face`, 400 twips high, `charset`, `italic`), SELECTOBJECT 0, TEXTOUT "bp".
fn greek_in(face: &str, charset: u8, italic: bool) -> Vec<u8> {
    let mut lf = i16s(&[-400, 0, 0, 0, 400]);
    lf.extend([u8::from(italic), 0, 0, charset, 0, 0, 0, 0]);
    let mut name = [0u8; 32];
    for (d, s) in name.iter_mut().zip(face.as_bytes()) {
        *d = *s;
    }
    lf.extend(name);
    let mut t = i16s(&[2]);
    t.extend(b"bp");
    t.extend(i16s(&[700, 100]));
    wmf(&[(0x02FB, lf), (0x012D, i16s(&[0])), (0x0521, t)])
}

fn export_of(picture: Vec<u8>) -> Vec<u8> {
    let mut p = Presentation::default();
    let media = p.add_media("image1.wmf", "image/x-wmf", picture).expect("media");
    let fill = PictureFill { media, ..Default::default() };
    let sh = Shape { id: ShapeId(600), xfrm: Some(Xfrm::new(100.0, 100.0, 400.0, 200.0)), kind: ShapeKind::Picture { fill }, ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    export(&p, &PdfOptions { layout: PageLayout::Slides, dpi: 72.0, ..Default::default() }).expect("export")
}

/// One shown character: its text (through ToUnicode), the /BaseFont of its font, and whether a
/// sheared text or graphics matrix (|c / d| > 0.1, or b likewise) was in effect when it was shown.
struct Shown {
    text: String,
    base_font: String,
    sheared: bool,
}

fn shear_of(m: [f64; 4]) -> bool {
    let [a, b, c, d] = m;
    (d.abs() > 1e-9 && (c / d).abs() > 0.1) || (a.abs() > 1e-9 && (b / a).abs() > 0.1)
}

fn mul(m: [f64; 6], n: [f64; 6]) -> [f64; 6] {
    [
        m[0] * n[0] + m[1] * n[2],
        m[0] * n[1] + m[1] * n[3],
        m[2] * n[0] + m[3] * n[2],
        m[2] * n[1] + m[3] * n[3],
        m[4] * n[0] + m[5] * n[2] + n[4],
        m[4] * n[1] + m[5] * n[3] + n[5],
    ]
}

fn shown(bytes: &[u8]) -> Vec<Shown> {
    let pdf = hayro_syntax::Pdf::new(bytes.to_vec()).expect("pdf");
    let page = &pdf.pages()[0];
    let resources = page.raw().get::<Dict<'_>>(b"Resources").expect("resources");
    let Some(fonts) = resources.get::<Dict<'_>>(b"Font") else { return Vec::new() };
    let mut maps = HashMap::<Vec<u8>, (String, HashMap<u16, String>)>::new();
    for key in fonts.keys() {
        let font = fonts.get::<Dict<'_>>(key.clone()).expect("font");
        let base = font.get::<Name<'_>>(b"BaseFont".as_slice()).map(|n| String::from_utf8_lossy(n.as_ref()).into_owned()).unwrap_or_default();
        let mut mapping = HashMap::<u16, String>::new();
        if let Some(cmap) = font.get::<Stream<'_>>(b"ToUnicode") {
            let cmap = String::from_utf8_lossy(&cmap.decoded().expect("cmap")).into_owned();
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
        maps.insert(key.as_ref().to_vec(), (base, mapping));
    }
    let mut out = Vec::new();
    let mut font = Vec::new();
    let mut ctm = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut stack = Vec::new();
    let mut tm = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let push = |out: &mut Vec<Shown>, font: &[u8], b: &[u8], m: [f64; 6]| {
        let Some((base, mapping)) = maps.get(font) else { return };
        for pair in b.chunks(2).filter(|c| c.len() == 2) {
            if let Some(s) = mapping.get(&u16::from_be_bytes([pair[0], pair[1]])) {
                out.push(Shown { text: s.clone(), base_font: base.clone(), sheared: shear_of([m[0], m[1], m[2], m[3]]) });
            }
        }
    };
    let mut ops = page.typed_operations();
    while let Some(op) = ops.next() {
        match op {
            TypedInstruction::SaveState(_) => stack.push(ctm),
            TypedInstruction::RestoreState(_) => ctm = stack.pop().unwrap_or(ctm),
            TypedInstruction::Transform(t) => {
                let n = [t.0.as_f64(), t.1.as_f64(), t.2.as_f64(), t.3.as_f64(), t.4.as_f64(), t.5.as_f64()];
                ctm = mul(n, ctm);
            }
            TypedInstruction::BeginText(_) => tm = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            TypedInstruction::SetTextMatrix(t) => tm = [t.0.as_f64(), t.1.as_f64(), t.2.as_f64(), t.3.as_f64(), t.4.as_f64(), t.5.as_f64()],
            TypedInstruction::TextFont(v) => font = v.0.as_ref().to_vec(),
            TypedInstruction::ShowText(v) => push(&mut out, &font, v.0.as_bytes(), mul(tm, ctm)),
            TypedInstruction::ShowTexts(v) => {
                for o in v.0.iter::<Object<'_>>() {
                    if let Object::String(s) = o {
                        push(&mut out, &font, s.as_bytes(), mul(tm, ctm));
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn greek(bytes: &[u8]) -> Vec<Shown> {
    let all = shown(bytes);
    let text: String = all.iter().map(|s| s.text.as_str()).collect();
    assert!(text.contains("\u{F062}\u{F070}"), "U+F062 U+F070 in the text layer, as PowerPoint writes Symbol letters: {text:?}");
    all.into_iter().filter(|s| s.text == "\u{F062}" || s.text == "\u{F070}").collect()
}

fn is_sans(base: &str) -> bool {
    let b = base.to_ascii_lowercase();
    ["carlito", "inter", "sans", "arial", "helvetica", "calibri", "verdana"].iter().any(|s| b.contains(s)) && !b.contains("serif")
        || b.contains("sans")
}

fn is_italic(base: &str) -> bool {
    let b = base.to_ascii_lowercase();
    b.contains("italic") || b.contains("oblique")
}

#[test]
fn italic_symbol_greek_is_slanted() {
    for g in greek(&export_of(greek_in("Symbol", 2, true))) {
        assert!(g.sheared || is_italic(&g.base_font), "{:?} drawn upright in {}", g.text, g.base_font);
    }
}

#[test]
fn symbol_greek_uses_a_serif_face() {
    for g in greek(&export_of(greek_in("Symbol", 2, true))) {
        assert!(!is_sans(&g.base_font), "{:?} drawn in sans face {}", g.text, g.base_font);
    }
}

/// Control: upright Symbol text stays upright.
#[test]
fn upright_symbol_greek_is_not_slanted() {
    for g in greek(&export_of(greek_in("Symbol", 2, false))) {
        assert!(!g.sheared && !is_italic(&g.base_font), "{:?} slanted in {}", g.text, g.base_font);
    }
}

/// Control: an italic Latin font keeps its own characters and is slanted.
#[test]
fn italic_times_text_is_slanted() {
    let all = shown(&export_of(greek_in("Times New Roman", 0, true)));
    let text: String = all.iter().map(|s| s.text.as_str()).collect();
    assert!(text.contains("bp"), "{text:?}");
    for g in all.iter().filter(|s| s.text == "b" || s.text == "p") {
        assert!(g.sheared || is_italic(&g.base_font), "{:?} drawn upright in {}", g.text, g.base_font);
    }
}
