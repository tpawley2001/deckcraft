//! Monotype Corsiva is a chancery design: its glyphs are italic in every style. When it is missing,
//! the stand-in must be drawn italic too (EB Garamond Italic when installed); the advance widths
//! still come from the measured table in `core_widths`.

use deckcraft_fonts::FontDb;

fn corsiva_missing(db: &FontDb) -> bool {
    !db.has_family("Monotype Corsiva")
}

#[test]
fn missing_corsiva_draws_italic_in_every_style() {
    let db = FontDb::global();
    if !corsiva_missing(db) {
        return;
    }
    for name in ["Monotype Corsiva", "monotype corsiva", " Monotype Corsiva "] {
        for style in ["Regular", "Bold", "Italic", "Bold Italic"] {
            let face = db.document_face(name, style);
            assert!(face.italic, "{name:?} {style}: got {} {} (upright)", face.family, face.style);
        }
    }
}

#[test]
fn missing_corsiva_prefers_eb_garamond_italic() {
    let db = FontDb::global();
    if !corsiva_missing(db) || !db.has_family("EB Garamond") {
        return;
    }
    let face = db.document_face("Monotype Corsiva", "Regular");
    assert_eq!(face.family, "EB Garamond");
    assert!(face.italic);
}

#[test]
fn corsiva_keeps_its_measured_widths() {
    assert!(deckcraft_fonts::has_measured_widths("Monotype Corsiva"));
}

#[test]
fn other_families_stay_upright() {
    let db = FontDb::global();
    for name in ["Garamond", "Book Antiqua", "Georgia", "Calibri", "Comic Sans MS", "Tahoma", "Times New Roman"] {
        if db.has_family(name) {
            continue;
        }
        let face = db.document_face(name, "Regular");
        assert!(!face.italic, "{name}: got {} {} (italic)", face.family, face.style);
    }
}
