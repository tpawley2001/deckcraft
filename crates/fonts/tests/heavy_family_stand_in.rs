//! A missing "Arial Black" (usWeightClass 900 for every style) is drawn in a black-weight face of its
//! stand-in, as heavy as PowerPoint draws it, not in the stand-in's regular or thin face.

use deckcraft_fonts::FontDb;

#[test]
fn missing_arial_black_draws_in_a_black_weight_stand_in() {
    let db = FontDb::global();
    if db.has_family("Arial Black") {
        return; // installed: drawn in itself
    }
    for style in ["Regular", "Bold", "Italic", "Bold Italic"] {
        let face = db.document_face("Arial Black", style);
        assert!(face.weight >= 800.0, "Arial Black {style}: stand-in {} weight {}", face.family, face.weight);
        assert_eq!(face.italic, style.contains("Italic"), "Arial Black {style}: italic flag ({})", face.family);
    }
}

#[test]
fn arial_regular_stays_regular_weight() {
    let face = FontDb::global().document_face("Arial", "Regular");
    assert!(face.weight < 600.0, "Arial Regular resolved to {} weight {}", face.family, face.weight);
}
