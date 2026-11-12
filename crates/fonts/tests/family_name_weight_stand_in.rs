//! A missing family whose NAME carries a heavy weight ("Arial Rounded MT Bold", "Britannic Bold",
//! "Rockwell Extra Bold", "Gill Sans Ultra Bold") is drawn in a bold-weight stand-in face, the
//! way PowerPoint draws it (its glyphs are bold in every style), not in a regular-weight face.
//! Measured on PowerPoint's PDF of a corpus deck: body text in "Arial Rounded MT Bold" with b=0
//! is drawn with bold strokes; we drew it in a regular-weight face.

use deckcraft_fonts::FontDb;

fn check(family: &str, min_weight: f32) {
    let db = FontDb::global();
    if db.has_family(family) {
        return; // installed: drawn in itself
    }
    for style in ["Regular", "Bold", "Italic", "Bold Italic"] {
        let face = db.document_face(family, style);
        assert!(face.weight >= min_weight, "{family} {style}: stand-in {} {} weight {}", face.family, face.style, face.weight);
    }
}

#[test]
fn arial_rounded_mt_bold_draws_bold() {
    check("Arial Rounded MT Bold", 700.0);
}

#[test]
fn unmeasured_bold_named_families_draw_bold() {
    for family in ["Britannic Bold", "Copperplate Gothic Bold", "Rockwell Extra Bold", "Gill Sans Ultra Bold", "Tw Cen MT Condensed Extra Bold"] {
        check(family, 700.0);
    }
}

#[test]
fn heavy_families_stay_heavy() {
    check("Arial Black", 800.0);
}

#[test]
fn ordinary_families_keep_the_requested_weight() {
    let db = FontDb::global();
    for family in ["Arial", "Calibri", "Tahoma", "Verdana", "Times New Roman", "Some Unknown Family", "Boldface Sans"] {
        let face = db.document_face(family, "Regular");
        assert!(face.weight < 600.0, "{family} Regular resolved to {} weight {}", face.family, face.weight);
    }
}
