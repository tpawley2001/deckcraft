//! Book Antiqua drawn by its closest-width stand-in Merriweather (when neither Book Antiqua nor the
//! look-alike Domitian is installed) advances by Book Antiqua's measured widths, which are narrower
//! than Merriweather's. The stand-in's outlines are narrowed by the measured sentence-width ratio
//! (Book Antiqua advances / Merriweather advances) so its glyphs fit their cells.

use super::*;
use crate::fontdb::stand_in_outline_scale;

/// (style, expected outline scale of Merriweather drawing Book Antiqua).
/// Only bold is narrowed: a 2026-11-30 corpus A/B showed narrowed regular and italic text drawn gappy
/// against PowerPoint (lower SSIM), while narrowed bold no longer crowds (higher SSIM).
const CASES: &[(&str, f64)] = &[("Regular", 1.0), ("Bold", 0.947), ("Italic", 1.0), ("Bold Italic", 0.947)];

#[test]
fn table_gives_book_antiqua_merriweather_scales() {
    for (style, want) in CASES {
        let got = stand_in_outline_scale("Book Antiqua", "Merriweather", style);
        assert!((got - want).abs() < 1e-9, "Book Antiqua {style} via Merriweather: {got}, want {want}");
        // Names are trimmed and case-insensitive.
        let got = stand_in_outline_scale(" book antiqua ", "MERRIWEATHER", style);
        assert!((got - want).abs() < 1e-9, "case-insensitive Book Antiqua {style}: {got}, want {want}");
    }
}

#[test]
fn other_pairs_are_drawn_as_designed() {
    for (family, stand_in) in
        [("Georgia", "Merriweather"), ("Book Antiqua", "Liberation Serif"), ("Book Antiqua", "Domitian"), ("Garamond", "EB Garamond")]
    {
        for style in ["Regular", "Bold", "Italic", "Bold Italic"] {
            assert_eq!(stand_in_outline_scale(family, stand_in, style), 1.0, "{family} via {stand_in} {style}");
        }
    }
}

#[test]
fn document_face_narrows_merriweather_for_book_antiqua() {
    let db = FontDb::global();
    for (style, want) in CASES {
        let doc = db.document_face("Book Antiqua", style);
        if !doc.family.eq_ignore_ascii_case("Merriweather") {
            continue; // Book Antiqua, Domitian or another stand-in is installed here
        }
        let own = db.face(&doc.family, &doc.style);
        let got = doc.x_scale() / own.x_scale();
        assert!((got - want).abs() < 1e-6, "Book Antiqua {style} drawn by Merriweather at x-scale {got}, want {want}");
    }
    // Georgia's stand-in is not narrowed.
    let doc = db.document_face("Georgia", "Bold");
    if doc.family.eq_ignore_ascii_case("Merriweather") {
        assert_eq!(doc.x_scale(), db.face(&doc.family, &doc.style).x_scale(), "Georgia Bold via Merriweather");
    }
}
