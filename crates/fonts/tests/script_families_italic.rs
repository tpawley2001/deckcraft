//! Office's script and handwriting families are cursive (italic) designs in every style:
//! PowerPoint's PDF exports embed them as italic faces (e.g. "Lucida Handwriting Italic"). When one
//! is missing, its stand-in is drawn in an italic face, like Monotype Corsiva's, not upright.

use deckcraft_fonts::FontDb;

const SCRIPT_FAMILIES: &[&str] = &["Lucida Handwriting", "Lucida Calligraphy", "Brush Script MT", "Script MT Bold", "Mistral", "Monotype Corsiva"];

#[test]
fn missing_script_families_draw_italic() {
    let db = FontDb::global();
    for family in SCRIPT_FAMILIES {
        if db.has_family(family) {
            continue; // installed: drawn in itself
        }
        for style in ["Regular", "Bold"] {
            let face = db.document_face(family, style);
            assert!(face.italic, "{family} {style}: stand-in {} {} is upright", face.family, face.style);
        }
    }
}

#[test]
fn script_mt_bold_stays_bold() {
    let db = FontDb::global();
    if db.has_family("Script MT Bold") {
        return;
    }
    let face = db.document_face("Script MT Bold", "Regular");
    assert!(face.weight >= 600.0, "Script MT Bold: stand-in {} {} weight {}", face.family, face.style, face.weight);
}

#[test]
fn upright_families_stay_upright() {
    let db = FontDb::global();
    for family in ["Arial", "Calibri", "Times New Roman", "Lucida Sans Unicode", "Lucida Console", "Some Unknown Family"] {
        let face = db.document_face(family, "Regular");
        assert!(!face.italic, "{family} Regular resolved to italic {} {}", face.family, face.style);
    }
}
