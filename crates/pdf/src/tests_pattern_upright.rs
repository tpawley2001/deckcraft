//! Vector PDF export writes a preset pattern fill's tiling pattern upright (a positive y scale in
//! its `/Matrix`), as PowerPoint's PDF export does, while the tile image keeps its place on the
//! page. Viewers phase the rows of a y-flipped pattern differently at low resolutions.

use std::sync::Arc;

use super::*;
use deckcraft_color::Rgba;
use deckcraft_model::style::{ColorRef, Fill, PatternFill};
use deckcraft_model::{Shape, ShapeId, Xfrm};
use hayro_syntax::object::{Array, Dict, Number, Stream};

/// A 300 x 200 pt rectangle at (100, 100) filled with the two-colour preset `preset`.
fn pdf(preset: &str) -> Vec<u8> {
    let mut deck = deckcraft_model::defaults::new_presentation(None);
    let slide = Arc::make_mut(&mut deck.slides[0]);
    slide.shapes.clear();
    slide.shapes.push(Shape {
        id: ShapeId(900),
        xfrm: Some(Xfrm::new(100.0, 100.0, 300.0, 200.0)),
        fill: Some(Fill::Pattern(PatternFill { preset: preset.into(), fg: ColorRef::rgb(Rgba::rgb(32, 64, 96)), bg: ColorRef::rgb(Rgba::WHITE) })),
        ..Default::default()
    });
    export_with(&deck, &PdfOptions { vector: true, dpi: 72.0, ..Default::default() }, false).expect("export")
}

/// The six numbers before the last `cm` ahead of the first `Do`.
fn image_cm(content: &[u8]) -> [f64; 6] {
    let text = String::from_utf8_lossy(content).replace('/', " /");
    let toks: Vec<&str> = text.split_ascii_whitespace().collect();
    let end = toks.iter().position(|t| *t == "Do").expect("the pattern draws the image");
    let cm = toks[..end].iter().rposition(|t| *t == "cm").expect("the image is placed with cm");
    let v: Vec<f64> = toks[cm - 6..cm].iter().map(|t| t.parse().expect("number")).collect();
    [v[0], v[1], v[2], v[3], v[4], v[5]]
}

/// PDF matrix product `a x b` (apply `a` first, then `b`).
fn mul(a: [f64; 6], b: [f64; 6]) -> [f64; 6] {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

/// The pattern's `/Matrix` and the image's `cm` inside the cell.
fn pattern(bytes: Vec<u8>) -> ([f64; 6], [f64; 6]) {
    let doc = hayro_syntax::Pdf::new(bytes).expect("pdf");
    let resources = doc.pages()[0].raw().get::<Dict>(b"Resources").expect("resources");
    let patterns = resources.get::<Dict>(b"Pattern").expect("a pattern");
    let keys: Vec<_> = patterns.keys().collect();
    assert_eq!(keys.len(), 1, "one tiling pattern");
    let pat = patterns.get::<Stream>(keys[0].clone()).expect("pattern stream");
    let m: Vec<f64> =
        pat.dict().get::<Array>(b"Matrix").map_or(vec![1.0, 0.0, 0.0, 1.0, 0.0, 0.0], |a| a.iter::<Number>().map(|n| n.as_f64()).collect());
    ([m[0], m[1], m[2], m[3], m[4], m[5]], image_cm(&pat.decoded().expect("decoded")))
}

#[test]
fn preset_pattern_matrix_is_upright() {
    for preset in ["ltHorz", "dnDiag", "pct50"] {
        let (m, _) = pattern(pdf(preset));
        assert!(m[3] > 0.0, "{preset}: pattern /Matrix {m:?} is y-flipped; PowerPoint writes an upright cell");
        assert!(m[0] > 0.0 && m[1].abs() < 1e-9 && m[2].abs() < 1e-9, "{preset}: pattern /Matrix {m:?}");
    }
}

#[test]
fn upright_preset_pattern_keeps_the_image_on_the_same_page_area() {
    // Measured from the y-flipped export (16 0 0 -16 0 16 cm in a [0.375 0 0 -0.375 0 540] cell
    // on a 540 pt page): each 16 x 16 tile image covers 6 x 6 pt, upright, top row at the page top.
    for preset in ["ltHorz", "dnDiag"] {
        let (m, cm) = pattern(pdf(preset));
        let c = mul(cm, m);
        let want = [6.0, 0.0, 0.0, 6.0, 0.0, 534.0];
        for (k, (got, want)) in c.iter().zip(want).enumerate() {
            assert!((got - want).abs() < 0.001, "{preset}: image placement on the page {c:?}, want {want:?} (entry {k})");
        }
    }
}
