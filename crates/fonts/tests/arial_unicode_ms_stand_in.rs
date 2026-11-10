//! "Arial Unicode MS" (not shipped with current Office) is drawn the way PowerPoint draws it when the
//! font is missing: in Arial, so here in Arial's stand-in, not in the Calibri fallback.

use deckcraft_fonts::{FontDb, MISSING_FONT_FAMILY, substitutes};

#[test]
fn arial_unicode_ms_substitutes_like_arial() {
    assert_eq!(substitutes("Arial Unicode MS"), substitutes("Arial"));
    assert_eq!(substitutes("arial unicode ms"), substitutes("Arial"));
}

#[test]
fn missing_arial_unicode_ms_takes_arials_face() {
    let db = FontDb::global();
    if db.has_family("Arial Unicode MS") {
        return; // installed: drawn in itself
    }
    for style in ["Regular", "Bold", "Italic", "Bold Italic"] {
        let face = db.document_face("Arial Unicode MS", style);
        assert_eq!(face.family, db.document_face("Arial", style).family, "{style}");
        if !db.has_family("Arial") {
            assert_ne!(face.family, db.face(MISSING_FONT_FAMILY, style).family, "{style}: not the Calibri stand-in");
        }
    }
}
