//! A missing "Arial Narrow" is drawn as Arial's metric twin (Liberation Sans) condensed to 82% in x:
//! Arial Narrow's advances (measured from PowerPoint's PDF export, crates/fonts/src/core_widths.rs)
//! are Arial's times 0.82, so this matches PowerPoint's glyph shapes, not just its line breaks.

use deckcraft_fonts::FontDb;

const STYLES: [&str; 4] = ["Regular", "Bold", "Italic", "Bold Italic"];

#[test]
fn arial_narrow_is_condensed_liberation_sans() {
    let db = FontDb::global();
    if db.has_family("Arial Narrow") {
        return; // installed: drawn in itself
    }
    for family in ["Arial Narrow", "ARIAL NARROW", "arial narrow"] {
        for style in STYLES {
            let face = db.document_face(family, style);
            assert_eq!(face.family, "Liberation Sans", "{family} {style}");
            assert!((face.x_scale() - 0.82).abs() < 1e-9, "{family} {style}: x_scale {}", face.x_scale());
            assert_eq!(face.italic, style.contains("Italic"), "{family} {style}");
            assert_eq!(face.weight >= 600.0, style.contains("Bold"), "{family} {style}: weight {}", face.weight);
        }
    }
}

#[test]
fn condensed_advances_match_measured_arial_narrow() {
    let db = FontDb::global();
    if db.has_family("Arial Narrow") {
        return;
    }
    // (char, Arial Narrow Regular advance in 1/1000 em, measured), from core_widths.rs.
    let regular = [('H', 592.0), ('a', 456.0), ('m', 683.0), ('i', 182.0), ('W', 774.0), (' ', 228.0)];
    let face = db.document_face("Arial Narrow", "Regular");
    for (c, want) in regular {
        let got = face.advance(face.glyph_for(c)) * face.x_scale() / face.upem * 1000.0;
        assert!((got - want).abs() <= 1.5, "{c:?}: condensed advance {got:.1}, PowerPoint {want}");
    }
}

#[test]
fn ordinary_faces_are_not_condensed() {
    // Guard: Arial / Liberation Sans text next to Arial Narrow text stays full width.
    let db = FontDb::global();
    for family in ["Arial", "Liberation Sans", "Calibri", "Helvetica", "Times New Roman"] {
        for style in STYLES {
            let face = db.document_face(family, style);
            assert_eq!(face.x_scale(), 1.0, "{family} {style} -> {} {}", face.family, face.style);
        }
    }
    // Asking for Arial Narrow first must not leave a condensed face in the shared cache.
    let _ = db.document_face("Arial Narrow", "Regular");
    assert_eq!(db.document_face("Arial", "Regular").x_scale(), 1.0);
    assert_eq!(db.document_face("Liberation Sans", "Regular").x_scale(), 1.0);
}
